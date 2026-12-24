package whitebag;

import javax.swing.*;
import java.awt.*;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.Set;
import java.util.TreeMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Private 2.34.x Enchant planner foundation.
 *
 * Reads the live character, vault snapshot and extracted game XML to build a cautious planning view.
 * Costs and odds are shown only where the source data supports them.
 */
final class EnchantPlannerPage extends MoreTabs.Page {
    private final MeTracker me;
    private final VaultStore vault;
    private final String[] gearNames = {"Weapon", "Ability", "Armor", "Ring"};
    private int selectedItemType = -1;
    private int selectedSlotCount = 0;
    private int selectedArtifactType = -1;
    private boolean keepCurrentRolls = true;
    private final List<GoalTarget> goalTargets = new ArrayList<>();
    private String liveStatus = "Waiting for an enchantment data change in the vault.";

    private static final class GoalTarget {
        String enchantmentId = "";
        int minimumTier = 1;
        boolean have;
    }

    EnchantPlannerPage(MeTracker me, VaultStore vault) {
        this.me = me;
        this.vault = vault;
        ItemXml.whenLoaded = this::changed;
        EnchantData.whenLoaded = this::changed;
        ItemXml.startLoading();
        EnchantData.startLoading();
    }

    @Override
    void prepare() {
        ItemXml.startLoading();
        EnchantData.startLoading();
    }

    @Override
    void fill() {
        list.add(AboutMe.left(new Pixel.Heading("enchant planner", 2)));
        gap(4);
        list.add(AboutMe.left(Pixel.note("A little workshop for planning your gear. The pup only uses values read from your game files.")));
        gap(12);

        MeTracker.Thing character = me.character();
        int classType = character == null ? -1 : character.objectType;
        String className = classType < 0 ? "Waiting for character" : AboutMe.objectName(classType, "Unknown class");
        list.add(card("Your class", className));
        gap(8);

        list.add(AboutMe.left(new Pixel.Heading("your gear", 3)));
        int[] equipped = me.equipped();
        int[] rarities = me.equippedRarity();
        if (equipped == null) {
            list.add(AboutMe.left(Pixel.note("Load into the game and the pup will fill in your four equipment slots.")));
        } else {
            for (int i = 0; i < 4; i++) {
                int id = i < equipped.length ? equipped[i] : -1;
                String item = id <= 0 ? "Empty" : ItemInfo.of(id).name;
                int rarity = rarities == null || i >= rarities.length ? 0 : rarities[i];
                String rarityName = rarity >= 1 && rarity <= 4 ? Enchant.values()[rarity].label : "No rarity data";
                ItemXml.Info xml = id > 0 ? ItemXml.of(id) : null;
                String slots = xml == null || id <= 0 ? "" : " · slot type " + (xml.slotType > 0 ? xml.slotType : "unknown");
                String enchantData = id <= 0 ? "" : slotDetails(id);
                // Reuse the game's extracted item sprite so the gear panel shows the actual equipped item.
                // The enchantment rarity stays visible beside the item name, with slot/enchantment details below.
                list.add(AboutMe.left(new AboutMe.Card(id, gearNames[i], item,
                        rarityName + slots + (enchantData.isEmpty() ? "" : " · " + enchantData))));
                gap(5);
            }
        }

        gap(10);
        list.add(AboutMe.left(new Pixel.Heading("vault & gift chest", 3)));
        VaultStore.Copy copy = vault.copy(Owned.seasonal(character));
        int[] stored = concat(copy.vault, copy.gifts);
        int count = 0;
        for (int id : stored) if (id > 0) count++;
        list.add(AboutMe.left(Pixel.note(count + " stored item(s) available to inspect. This is the live vault snapshot, not a guessed artifact list.")));
        EnchantData loadedData = EnchantData.peek();
        if (loadedData != null) {
            Map<Integer, Integer> artifactCounts = new LinkedHashMap<>();
            for (int id : stored) if (id > 0 && loadedData.artifact(id) != null)
                artifactCounts.put(id, artifactCounts.getOrDefault(id, 0) + 1);
            list.add(AboutMe.left(new Pixel.Heading("artifact inventory", 3)));
            if (artifactCounts.isEmpty()) {
                list.add(AboutMe.left(Pixel.note("No recognised Enchanter artifacts in the current vault or gift chest snapshot.")));
            } else {
                for (Map.Entry<Integer, Integer> entry : artifactCounts.entrySet()) {
                    EnchantData.Artifact artifact = loadedData.artifact(entry.getKey());
                    String detail = artifact.name + " ×" + entry.getValue() + " · " + artifact.pool
                            + " · " + artifact.dustAmount + " " + artifact.dustType
                            + " · charge consumption chance " + String.format(java.util.Locale.ROOT,"%.1f%%",artifact.consumeProbability*100.0);
                    list.add(card("Artifact", detail));
                    gap(4);
                }
            }
            gap(6);
        }
        if (count > 0) {
            List<Integer> ids = new ArrayList<>();
            for (int id : stored) if (id > 0) ids.add(id);
            Collections.sort(ids, Comparator.comparing((Integer id) -> ItemInfo.of(id).name, String.CASE_INSENSITIVE_ORDER));
            int shown = Math.min(ids.size(), 36);
            JPanel grid = new JPanel(new GridLayout(0, 2, 8, 4));
            grid.setOpaque(false);
            for (int i = 0; i < shown; i++) {
                int id = ids.get(i);
                ItemInfo info = ItemInfo.of(id);
                String artifact = artifactDetails(id);
                JLabel label = new JLabel("<html>" + escape(info.name)
                        + (artifact.isEmpty() ? "" : "<br><span style='color:#76627f'>" + escape(artifact) + "</span>")
                        + "</html>");
                label.setFont(Cute.font(Font.PLAIN, 12));
                label.setForeground(Pixel.INK);
                label.setToolTipText("Item type " + id);
                grid.add(label);
            }
            list.add(AboutMe.left(grid));
            if (ids.size() > shown) list.add(AboutMe.left(Pixel.note("Showing the first " + shown + " items; " + (ids.size() - shown) + " more are stored.")));
        } else {
            list.add(AboutMe.left(Pixel.note(copy.at == 0 ? "The pup has not received a vault snapshot yet. Visit your vault in-game." : "No items in the saved vault or gift chest.")));
        }

        gap(12);
        EnchantData data = EnchantData.peek();
        addEquippedDustSummary(data);
        addPlannerControls(data, character);
        list.add(card("Game enchant data",
                data == null ? "Reading enchantment definitions, item costs, pool weights and artifact rules from assets/xml…"
                        : data.enchantments().size() + " enchantments · " + data.pools().size() + " pools · "
                        + data.artifacts().size() + " artifact definitions loaded from the game files."));
        gap(6);
        list.add(AboutMe.left(Pixel.note("Base item dust, artifact costs and pool weights are read from the game XML. Locked-slot pricing and exact live Enchanter behaviour still need verification.")));
        gap(4);
        list.add(AboutMe.left(Pixel.note("Set up multiple goals above. Exact live Enchanter step tracking still needs packet-level verification in-game.")));
    }

    private static final class ItemChoice {
        final int type; final String name;
        ItemChoice(int type,String name){this.type=type;this.name=name;}
        public String toString(){return name;}
    }
    private static final class GoalChoice {
        final String id; final String name;
        GoalChoice(String id,String name){this.id=id;this.name=name;}
        public String toString(){return name;}
    }
    private static final class ArtifactChoice {
        final int type; final String name;
        ArtifactChoice(int type,String name){this.type=type;this.name=name;}
        public String toString(){return name;}
    }
    private void addPlannerControls(EnchantData data,MeTracker.Thing character) {
        list.add(AboutMe.left(new Pixel.Heading("plan a roll",3)));
        if(data==null || !ItemXml.ready()){list.add(AboutMe.left(Pixel.note("The pup is still reading the game files.")));return;}
        Map<Integer,String> options=new LinkedHashMap<>();
        int[] equipped=me.equipped();
        if(equipped!=null)for(int id:equipped)if(id>0 && data.equipment(id)!=null)options.put(id,ItemInfo.of(id).name+" · equipped");
        VaultStore.Copy copy=vault.copy(Owned.seasonal(character));
        for(int id:concat(copy.vault,copy.gifts))if(id>0 && data.equipment(id)!=null)options.putIfAbsent(id,ItemInfo.of(id).name+" · vault");
        if(options.isEmpty()){list.add(AboutMe.left(Pixel.note("No enchantable gear found in the current gear or vault snapshot.")));return;}
        List<ItemChoice> choices=new ArrayList<>();
        for(Map.Entry<Integer,String> e:options.entrySet())choices.add(new ItemChoice(e.getKey(),e.getValue()));
        if(!options.containsKey(selectedItemType))selectedItemType=choices.get(0).type;
        JComboBox<ItemChoice> itemBox=new JComboBox<>(choices.toArray(new ItemChoice[0]));
        for(int i=0;i<choices.size();i++)if(choices.get(i).type==selectedItemType)itemBox.setSelectedIndex(i);
        itemBox.addActionListener(e->{ItemChoice c=(ItemChoice)itemBox.getSelectedItem();if(c!=null){selectedItemType=c.type;changed();}});
        list.add(formRow("Item",itemBox));
        int initialSlots=selectedSlotCount>0?selectedSlotCount:1;
        if(equipped!=null){int[] rarities=me.equippedRarity();for(int i=0;i<equipped.length;i++)if(equipped[i]==selectedItemType && selectedSlotCount==0 && rarities!=null && rarities[i]>0)initialSlots=rarities[i];}
        JComboBox<Integer> slots=new JComboBox<>(new Integer[]{1,2,3,4});slots.setSelectedItem(initialSlots);
        selectedSlotCount=(Integer)slots.getSelectedItem();
        slots.addActionListener(e->{selectedSlotCount=(Integer)slots.getSelectedItem();changed();});
        list.add(formRow("Enchantment slots",slots));
        List<EnchantData.Artifact> availableArtifacts=new ArrayList<>();
        VaultStore.Copy artifactCopy=vault.copy(Owned.seasonal(character));
        for(int id:concat(artifactCopy.vault,artifactCopy.gifts))if(id>0){
            EnchantData.Artifact a=data.artifact(id);
            if(a!=null && availableArtifacts.stream().noneMatch(x->x.type==a.type))availableArtifacts.add(a);
        }
        availableArtifacts.sort(Comparator.comparing(a->a.name,String.CASE_INSENSITIVE_ORDER));
        List<ArtifactChoice> artifactChoices=new ArrayList<>();
        artifactChoices.add(new ArtifactChoice(-1,"No artifact"));
        for(EnchantData.Artifact a:availableArtifacts)artifactChoices.add(new ArtifactChoice(a.type,a.name+" · "+a.dustAmount+" "+a.dustType));
        if(artifactChoices.stream().noneMatch(a->a.type==selectedArtifactType))selectedArtifactType=-1;
        JComboBox<ArtifactChoice> artifactBox=new JComboBox<>(artifactChoices.toArray(new ArtifactChoice[0]));
        for(int i=0;i<artifactChoices.size();i++)if(artifactChoices.get(i).type==selectedArtifactType)artifactBox.setSelectedIndex(i);
        artifactBox.addActionListener(e->{ArtifactChoice a=(ArtifactChoice)artifactBox.getSelectedItem();if(a!=null){selectedArtifactType=a.type;changed();}});
        list.add(formRow("Artifact / tarot",artifactBox));
        EnchantData.Artifact selectedArtifact=data.artifact(selectedArtifactType);
        if(selectedArtifact!=null){
            list.add(card("Artifact cost per reroll",selectedArtifact.dustAmount+" "+selectedArtifact.dustType
                    +" each reroll · chance artifact charge is consumed "+String.format(java.util.Locale.ROOT,"%.1f%%",selectedArtifact.consumeProbability*100.0)
                    +" · boosts pool "+selectedArtifact.pool));
            list.add(AboutMe.left(Pixel.note("Item and artifact dust are shown separately because they may use different dust colours. Artifact usage is not included in the item dust total.")));
        }else{
            list.add(AboutMe.left(Pixel.note("Artifact dust is charged on each reroll; the consumption chance controls whether an artifact charge is used up. Costs are listed separately.")));
        }
        List<GoalChoice> goals=new ArrayList<>();
        for(EnchantData.Enchantment en:data.enchantments())if(en.id!=null && !en.id.isEmpty() && en.name!=null && !en.name.isEmpty() && en.labels.contains("ROLLABLE"))goals.add(new GoalChoice(en.id,en.name));
        goals.sort(Comparator.comparing(g->g.name,String.CASE_INSENSITIVE_ORDER));
        if(!goals.isEmpty()){
            if(goalTargets.isEmpty())goalTargets.add(new GoalTarget());
            for(GoalTarget target:goalTargets)if(goals.stream().noneMatch(g->g.id.equals(target.enchantmentId)))target.enchantmentId=goals.get(0).id;
            list.add(AboutMe.left(new Pixel.Heading("your enchantment goals",3)));
            list.add(AboutMe.left(Pixel.note(liveStatus)));
            for(int goalIndex=0;goalIndex<goalTargets.size();goalIndex++){
                final int index=goalIndex;
                GoalTarget target=goalTargets.get(index);
                JPanel goalPanel=new JPanel();
                goalPanel.setLayout(new BoxLayout(goalPanel,BoxLayout.Y_AXIS));
                goalPanel.setOpaque(true);goalPanel.setBackground(Pixel.LAV_SOFT);
                goalPanel.setBorder(BorderFactory.createCompoundBorder(BorderFactory.createLineBorder(Pixel.LINE),BorderFactory.createEmptyBorder(7,9,7,9)));
                JLabel heading=new JLabel("Goal "+(index+1));
                heading.setFont(Cute.font(Font.BOLD,12));heading.setForeground(Pixel.MUTED);goalPanel.add(heading);
                JComboBox<GoalChoice> goalBox=new JComboBox<>(goals.toArray(new GoalChoice[0]));
                for(int i=0;i<goals.size();i++)if(goals.get(i).id.equals(target.enchantmentId))goalBox.setSelectedIndex(i);
                goalBox.addActionListener(e->{GoalChoice g=(GoalChoice)goalBox.getSelectedItem();if(g!=null){target.enchantmentId=g.id;changed();}});
                goalPanel.add(formRow("Enchantment",goalBox));
                int maxTier=maximumTierForGoal(data,target.enchantmentId);
                if(target.minimumTier>maxTier)target.minimumTier=maxTier;
                Integer[] tierOptions=new Integer[maxTier];
                for(int tier=1;tier<=maxTier;tier++)tierOptions[tier-1]=tier;
                JComboBox<Integer> tierBox=new JComboBox<>(tierOptions);
                tierBox.setSelectedItem(target.minimumTier);
                tierBox.addActionListener(e->{target.minimumTier=(Integer)tierBox.getSelectedItem();changed();});
                goalPanel.add(formRow("Minimum tier",tierBox));
                JCheckBox haveIt=new JCheckBox("Already have this (otherwise: want it)",target.have);
                haveIt.setOpaque(false);haveIt.setFont(Cute.font(Font.PLAIN,12));haveIt.setForeground(Pixel.INK);
                haveIt.addActionListener(e->{target.have=haveIt.isSelected();changed();});
                goalPanel.add(haveIt);
                Set<String> existing=keptEnchantments(selectedItemType,equipped,character);
                boolean automaticallyOwned=goalAlreadySatisfied(data,target,existing);
                boolean owned=target.have || automaticallyOwned;
                Set<String> kept=keepCurrentRolls?existing:Collections.emptySet();
                int effectiveMinimumTier=data.minimumTierForGoal(target.enchantmentId,target.minimumTier);
                Double chance=data.probabilityForEquipmentGoal(selectedItemType,data.goalLabels(target.enchantmentId),effectiveMinimumTier,kept,selectedArtifact==null?null:selectedArtifact.pool);
                String odds=owned?"Owned — excluded from the wanted-goal count":chance==null?"Odds unavailable for this item and pool":String.format(java.util.Locale.ROOT,"%.3f%% per eligible roll",chance*100.0);
                JLabel result=new JLabel(odds);result.setFont(Cute.font(Font.PLAIN,12));result.setForeground(Pixel.INK);goalPanel.add(result);
                if(!owned && chance!=null && chance>0.0 && chance<=1.0){
                    int lucky=geometricRolls(chance,0.10), average=(int)Math.ceil(1.0/chance), unlucky=geometricRolls(chance,0.90);
                    String range="Rolls to hit · lucky "+lucky+" · average "+average+" · unlucky "+unlucky;
                    goalPanel.add(new JLabel(range));
                }
                if(goalTargets.size()>1){
                    JButton remove=new JButton("Remove goal");
                    remove.addActionListener(e->{if(goalTargets.size()>1){goalTargets.remove(index);changed();}});
                    goalPanel.add(remove);
                }
                goalPanel.setAlignmentX(Component.LEFT_ALIGNMENT);
                goalPanel.setMaximumSize(new Dimension(Integer.MAX_VALUE,goalPanel.getPreferredSize().height+8));
                list.add(AboutMe.left(goalPanel));gap(5);
            }
            JButton addGoal=new JButton("＋ Add another goal");
            addGoal.setFont(Cute.font(Font.BOLD,12));
            addGoal.setEnabled(goalTargets.size()<8);
            addGoal.addActionListener(e->{if(goalTargets.size()<8){goalTargets.add(new GoalTarget());changed();}});
            list.add(AboutMe.left(addGoal));
            JCheckBox keep=new JCheckBox("Keep the other enchantments currently on this equipped item",keepCurrentRolls);
            keep.setOpaque(false);keep.setFont(Cute.font(Font.PLAIN,12));keep.setForeground(Pixel.INK);
            keep.setEnabled(keptEnchantments(selectedItemType,equipped,character).size()>0);
            keep.addActionListener(e->{keepCurrentRolls=keep.isSelected();changed();});
            list.add(AboutMe.left(keep));
        }
        EnchantData.Equipment eq=data.equipment(selectedItemType);
        int slotCount=(Integer)slots.getSelectedItem();
        Integer dust=data.baseItemDust(selectedItemType,slotCount);
        list.add(card("Base item reroll dust",dust==null?"Base dust unavailable":dust+" "+eq.dustType));
        list.add(AboutMe.left(Pixel.note("Locked-slot surcharges are not included. The game XML contains template-specific LockCost values, but their mapping to this item's Enchanter price has not been verified yet.")));
        if(dust!=null){
            list.add(AboutMe.left(Pixel.note("Dust totals are estimated from each wanted goal's individual odds. Lucky = 10th-percentile rolls; unlucky = 90th-percentile rolls. These are planning estimates, not a guaranteed sequence.")));
        }
        if(dust!=null){
            double averageRolls=0.0, averageArtifactDust=0.0, expectedConsumed=0.0;
            long luckyRolls=0, unluckyRolls=0;
            int planned=0;
            Set<String> existingForRoute=keptEnchantments(selectedItemType,equipped,character);
            Set<String> keptForRoute=keepCurrentRolls?existingForRoute:Collections.emptySet();
            for(GoalTarget target:goalTargets)if(!target.have && !goalAlreadySatisfied(data,target,existingForRoute)){
                int effectiveMinimumTier=data.minimumTierForGoal(target.enchantmentId,target.minimumTier);
                Double p=data.probabilityForEquipmentGoal(selectedItemType,data.goalLabels(target.enchantmentId),effectiveMinimumTier,keptForRoute,selectedArtifact==null?null:selectedArtifact.pool);
                if(p!=null && p>0.0){
                    int lucky=geometricRolls(p,0.10), unlucky=geometricRolls(p,0.90);
                    double average=1.0/p;
                    luckyRolls+=lucky;unluckyRolls+=unlucky;averageRolls+=average;
                    if(selectedArtifact!=null){
                        averageArtifactDust+=average*selectedArtifact.dustAmount;
                        expectedConsumed+=average*selectedArtifact.consumeProbability;
                    }
                    planned++;
                }
            }
            if(planned>0){
                long luckyItemDust=(long)luckyRolls*dust, averageItemDust=(long)Math.ceil(averageRolls*dust), unluckyItemDust=(long)unluckyRolls*dust;
                String routeCosts="Goals with usable odds: "+planned+" · rolls lucky / average / unlucky: "+luckyRolls+" / "+String.format(java.util.Locale.ROOT,"%.1f",averageRolls)+" / "+unluckyRolls
                        +" · base item dust: "+luckyItemDust+" / "+averageItemDust+" / "+unluckyItemDust+" "+eq.dustType;
                Map<String,long[]> byColour=new TreeMap<>();
                long[] itemRange=byColour.computeIfAbsent(eq.dustType,k->new long[3]);
                itemRange[0]+=luckyItemDust;itemRange[1]+=averageItemDust;itemRange[2]+=unluckyItemDust;
                if(selectedArtifact!=null){
                    routeCosts+=" · artifact dust per reroll (average total): "+(long)Math.ceil(averageArtifactDust)+" "+selectedArtifact.dustType
                            +" · expected artifact charges used: "+String.format(java.util.Locale.ROOT,"%.2f",expectedConsumed);
                    long[] artifactRange=byColour.computeIfAbsent(selectedArtifact.dustType,k->new long[3]);
                    artifactRange[0]+=(long)luckyRolls*selectedArtifact.dustAmount;
                    artifactRange[1]+=(long)Math.ceil(averageArtifactDust);
                    artifactRange[2]+=(long)unluckyRolls*selectedArtifact.dustAmount;
                }
                StringBuilder split=new StringBuilder();
                for(Map.Entry<String,long[]> entry:byColour.entrySet()){
                    if(split.length()>0)split.append(" · ");
                    split.append(entry.getKey()).append(": ").append(entry.getValue()[0]).append(" / ")
                            .append(entry.getValue()[1]).append(" / ").append(entry.getValue()[2]);
                }
                routeCosts+=" · dust by colour (lucky / average / unlucky): "+split;
                list.add(card("Sequential multi-goal estimate",routeCosts));
                list.add(AboutMe.left(Pixel.note("This adds individual goal estimates as if pursued sequentially, but keeps the same base item price at every stage. Artifact dust is charged on every reroll; the artifact consumption probability estimates charges used, not dust saved. Locked-slot surcharges, changing odds after each kept roll and optimal goal ordering are not included.")));
            }
        }
    }
    /** Base reroll dust for the currently worn set, grouped by its actual XML dust colour. */
    private void addEquippedDustSummary(EnchantData data) {
        if(data==null)return;
        int[] gear=me.equipped(), slots=me.equippedRarity();
        if(gear==null || slots==null)return;
        Map<String,Integer> totals=new TreeMap<>();
        List<String> details=new ArrayList<>();
        for(int i=0;i<Math.min(4,gear.length);i++){
            if(i>=slots.length || gear[i]<=0 || slots[i]<1 || slots[i]>4)continue;
            EnchantData.Equipment item=data.equipment(gear[i]);
            Integer cost=data.baseItemDust(gear[i],slots[i]);
            if(item==null || cost==null)continue;
            totals.put(item.dustType,totals.getOrDefault(item.dustType,0)+cost);
            details.add(gearNames[i]+": "+ItemInfo.of(gear[i]).name+" · "+slots[i]+" slot(s) · "+cost+" "+item.dustType);
        }
        if(details.isEmpty())return;
        list.add(AboutMe.left(new Pixel.Heading("worn set dust estimate",3)));
        for(String detail:details)list.add(AboutMe.left(Pixel.note(detail)));
        StringBuilder total=new StringBuilder();
        for(Map.Entry<String,Integer> e:totals.entrySet()){
            if(total.length()>0)total.append(" · ");
            total.append(e.getValue()).append(" ").append(e.getKey());
        }
        list.add(card("Full worn set · one base reroll each",total.toString()));
        list.add(AboutMe.left(Pixel.note("This is the base cost for one reroll of each worn item, with no locks or artifacts. Actual rerolls are paid separately per item.")));
        gap(6);
    }

    /** A vault-only item-code change was observed; match the selected worn item and tick off goals it now satisfies. */
    void liveEnchantDataChanged(String before,String after) {
        // Snapshot the selection and worn slots when the packet callback arrives. The user may
        // change the planner selection before the EDT processes this update.
        final int selectedTypeAtChange=selectedItemType;
        final int[] gearAtChange=me.equipped();
        javax.swing.SwingUtilities.invokeLater(() -> {
            int index=-1,matches=0;
            if(gearAtChange!=null)for(int i=0;i<gearAtChange.length;i++)if(gearAtChange[i]==selectedTypeAtChange){index=i;matches++;}
            if(index<0 || matches!=1){
                liveStatus=matches>1
                        ?"More than one worn item has this item type, so the pup cannot safely identify which one changed."
                        :"Enchantment data changed in the vault, but the selected item is not currently worn; automatic goal matching is unavailable.";
                changed();
                return;
            }
            String[] oldCodes=before.split(",",-1),newCodes=after.split(",",-1);
            if(index>=oldCodes.length || index>=newCodes.length || oldCodes[index].equals(newCodes[index]))return;
            EnchantData data=EnchantData.peek();
            Enchant.Code oldCode=Enchant.read(oldCodes[index]),newCode=Enchant.read(newCodes[index]);
            if(data==null || oldCode==null || newCode==null || oldCode.slots==null || newCode.slots==null){
                liveStatus="The worn item's enchantment data changed, but the new slot code could not be read safely.";
                changed();
                return;
            }
            selectedSlotCount=Math.max(1,newCode.slots.size());
            List<Integer> newlyRolled=new ArrayList<>();
            for(int slot=0;slot<newCode.slots.size();slot++){
                int next=newCode.slots.get(slot);
                int previous=slot<oldCode.slots.size()?oldCode.slots.get(slot):-3;
                if(next>=0 && next!=previous)newlyRolled.add(next);
            }
            List<String> matched=new ArrayList<>();
            for(int id:newlyRolled){
                EnchantData.Enchantment rolled=data.enchantment(id);
                if(rolled==null)continue;
                for(GoalTarget target:goalTargets)if(!target.have
                        && data.satisfiesGoal(rolled.id,target.enchantmentId,target.minimumTier)){
                    target.have=true;
                    matched.add(rolled.name);
                }
            }
            liveStatus=newlyRolled.isEmpty()
                    ?"Observed an item-data change, but no newly rolled enchantment slot could be identified."
                    :matched.isEmpty()
                    ?"Observed new enchantment roll(s) for the worn item in the vault. No current goal matched."
                    :"Observed new enchantment roll(s). Goal(s) now satisfied: "+String.join(", ",matched)+".";
            changed();
        });
    }

    /** Highest tier actually defined for this enchantment's label family in the loaded game data. */
    private static int maximumTierForGoal(EnchantData data,String enchantmentId) {
        if(data==null)return 1;
        Set<String> family=data.goalLabels(enchantmentId);
        int maximum=1;
        for(EnchantData.Enchantment enchantment:data.enchantments()) {
            if(!enchantment.labels.containsAll(family))continue;
            for(int tier=1;tier<=10;tier++)if(enchantment.labels.contains("TIER"+tier))maximum=Math.max(maximum,tier);
        }
        return maximum;
    }

    private static boolean hasTier(Set<String> labels,int minimum) {
        for(int tier=Math.max(1,minimum);tier<=10;tier++)if(labels.contains("TIER"+tier))return true;
        return minimum<=0;
    }

    private static boolean goalAlreadySatisfied(EnchantData data,GoalTarget target,Set<String> existingIds){
        if(data==null || target==null || existingIds==null || existingIds.isEmpty())return false;
        for(String id:existingIds)if(data.satisfiesGoal(id,target.enchantmentId,target.minimumTier))return true;
        return false;
    }

    private Set<String> keptEnchantments(int itemType,int[] equipped,MeTracker.Thing character){
        Set<String> kept=new HashSet<>();if(equipped==null || character==null)return kept;
        int index=-1,matches=0;for(int i=0;i<equipped.length;i++)if(equipped[i]==itemType){index=i;matches++;}
        // A type alone cannot distinguish duplicate copies in different gear slots.
        if(index<0 || matches!=1)return kept;
        String[] codes=character.s(packets.data.enums.StatType.UNIQUE_DATA_STRING).split(",",-1);if(index>=codes.length)return kept;
        List<Integer> ids=Enchant.slots(codes[index]);EnchantData data=EnchantData.peek();if(ids==null || data==null)return kept;
        for(int id:ids)if(id>=0){EnchantData.Enchantment en=data.enchantment(id);if(en!=null)kept.add(en.id);}return kept;
    }
    private static JComponent formRow(String label,JComponent control){
        JPanel row=new JPanel(new BorderLayout(10,0));row.setOpaque(false);JLabel title=new JLabel(label);
        title.setFont(Cute.font(Font.BOLD,12));title.setForeground(Pixel.MUTED);row.add(title,BorderLayout.WEST);row.add(control,BorderLayout.CENTER);
        row.setAlignmentX(Component.LEFT_ALIGNMENT);row.setMaximumSize(new Dimension(Integer.MAX_VALUE,36));return row;
    }
    /** Show equipment costs and slot chances exactly as defined in equip.xml. */
    private static String slotDetails(int itemType) {
        EnchantData data=EnchantData.peek();
        EnchantData.Equipment e=data==null?null:data.equipment(itemType);
        if(e==null)return "";
        StringBuilder out=new StringBuilder();
        if(!e.dustType.isEmpty())out.append(e.dustType.replace("Dust","").toLowerCase(java.util.Locale.ROOT)).append(" dust");
        if(e.dustAmounts.length>0)out.append(out.length()==0?"":" · ").append("base ").append(join(e.dustAmounts));
        if(e.slotChances.length>0)out.append(out.length()==0?"":" · ").append("slot chance ").append(join(e.slotChances));
        if(!e.enchantmentList.isEmpty())out.append(out.length()==0?"":" · ").append(e.enchantmentList);
        return out.toString();
    }

    /** Identify real artifact rules attached to vault items. */
    private static String artifactDetails(int itemType) {
        EnchantData data=EnchantData.peek();
        EnchantData.Artifact a=data==null?null:data.artifact(itemType);
        if(a==null)return "";
        return "Artifact · "+a.pool+" · "+a.dustAmount+" "+a.dustType+" · charge consumption chance "+String.format(java.util.Locale.ROOT,"%.1f%%",a.consumeProbability*100.0);
    }

    private static String join(int[] values) {
        StringBuilder b=new StringBuilder();
        for(int i=0;i<values.length;i++){if(i>0)b.append('/');b.append(values[i]);}
        return b.toString();
    }
    private static String join(double[] values) {
        StringBuilder b=new StringBuilder();
        for(int i=0;i<values.length;i++){if(i>0)b.append('/');b.append(Math.round(values[i]*1000.0)/1000.0);}
        return b.toString();
    }

    private static int[] concat(int[] a, int[] b) {
        int[] out = new int[(a == null ? 0 : a.length) + (b == null ? 0 : b.length)];
        int n = 0;
        if (a != null) for (int v : a) out[n++] = v;
        if (b != null) for (int v : b) out[n++] = v;
        return out;
    }

    private static JComponent card(String heading, String value) {
        JPanel panel = new JPanel();
        panel.setLayout(new BoxLayout(panel, BoxLayout.Y_AXIS));
        panel.setOpaque(true);
        panel.setBackground(Pixel.LAV_SOFT);
        panel.setBorder(BorderFactory.createCompoundBorder(
                BorderFactory.createLineBorder(Pixel.LINE),
                BorderFactory.createEmptyBorder(9, 11, 9, 11)));
        JLabel title = new JLabel(heading);
        title.setFont(Cute.font(Font.BOLD, 12));
        title.setForeground(Pixel.MUTED);
        JLabel body = new JLabel("<html>" + escape(value) + "</html>");
        body.setFont(Cute.font(Font.PLAIN, 13));
        body.setForeground(Pixel.INK);
        panel.add(title);
        panel.add(Box.createVerticalStrut(3));
        panel.add(body);
        panel.setAlignmentX(Component.LEFT_ALIGNMENT);
        panel.setMaximumSize(new Dimension(Integer.MAX_VALUE, panel.getPreferredSize().height + 4));
        return panel;
    }

    private static int geometricRolls(double chance,double probabilityOfSuccess) {
        if(chance>=1.0)return 1;
        if(chance<=0.0)return Integer.MAX_VALUE;
        return (int)Math.min(Integer.MAX_VALUE,Math.ceil(Math.log(1.0-probabilityOfSuccess)/Math.log(1.0-chance)));
    }

    private static String escape(String s) {
        return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
    }
}
