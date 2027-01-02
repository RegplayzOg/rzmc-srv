package dev.rzmc.bridge;

import com.google.common.collect.ArrayListMultimap;
import com.google.common.collect.HashMultimap;
import com.google.common.collect.Multimap;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import dev.rzmc.bridge.gen.GenItemMeta;
import java.util.ArrayList;
import java.util.Collection;
import java.util.EnumSet;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.serializer.gson.GsonComponentSerializer;
import net.kyori.adventure.text.serializer.legacy.LegacyComponentSerializer;
import net.md_5.bungee.api.chat.BaseComponent;
import net.md_5.bungee.chat.ComponentSerializer;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.Registry;
import org.bukkit.attribute.Attribute;
import org.bukkit.attribute.AttributeModifier;
import org.bukkit.configuration.serialization.ConfigurationSerializable;
import org.bukkit.configuration.serialization.ConfigurationSerialization;
import org.bukkit.configuration.serialization.SerializableAs;
import org.bukkit.enchantments.Enchantment;
import org.bukkit.inventory.EquipmentSlot;
import org.bukkit.inventory.ItemFlag;
import org.bukkit.inventory.ItemRarity;
import org.bukkit.inventory.meta.ItemMeta;
import org.bukkit.persistence.PersistentDataContainer;

@SerializableAs("ItemMeta")
public class RzmcItemMeta extends GenItemMeta implements ConfigurationSerializable {
    static final GsonComponentSerializer GSON = GsonComponentSerializer.gson();
    static final LegacyComponentSerializer LEGACY = LegacyComponentSerializer.legacySection();

    static {
        ConfigurationSerialization.registerClass(RzmcItemMeta.class, "ItemMeta");
    }

    protected Component customName;
    protected Component itemName;
    protected List<Component> lore;
    protected final Map<Enchantment, Integer> enchants = new LinkedHashMap<>();
    protected final Set<ItemFlag> flags = EnumSet.noneOf(ItemFlag.class);
    protected boolean unbreakable;
    protected Integer customModelData;
    protected Integer damage;
    protected Integer maxDamage;
    protected Integer repairCost;
    protected Integer enchantable;
    protected Integer maxStack;
    protected Boolean glint;
    protected boolean hideTooltip;
    protected boolean glider;
    protected boolean fireResistant;
    protected NamespacedKey itemModel;
    protected NamespacedKey tooltipStyle;
    protected ItemRarity rarity;
    protected Set<Material> canDestroy = new LinkedHashSet<>();
    protected Set<Material> canPlaceOn = new LinkedHashSet<>();
    protected Multimap<Attribute, AttributeModifier> attributes;
    protected RzmcPdc pdc = RzmcPdc.empty();
    protected final Map<String, String> raw = new LinkedHashMap<>();
    protected final Map<String, Object> bag = new LinkedHashMap<>();
    protected Material type = Material.AIR;

    public RzmcItemMeta() {
    }

    public RzmcItemMeta(Map<String, Object> map) {
        Object dn = map.get("display-name");
        if (dn instanceof String s) {
            customName = parseComponent(s);
        }
        Object in = map.get("item-name");
        if (in instanceof String s) {
            itemName = parseComponent(s);
        }
        Object lo = map.get("lore");
        if (lo instanceof List<?> l) {
            lore = new ArrayList<>();
            for (Object o : l) {
                lore.add(parseComponent(String.valueOf(o)));
            }
        }
        Object en = map.get("enchants");
        if (en instanceof Map<?, ?> m) {
            for (Map.Entry<?, ?> e : m.entrySet()) {
                Enchantment ench = enchantmentByName(String.valueOf(e.getKey()));
                if (ench != null && e.getValue() instanceof Number n) {
                    enchants.put(ench, n.intValue());
                }
            }
        }
        Object fl = map.get("ItemFlags");
        if (fl instanceof List<?> l) {
            for (Object o : l) {
                try {
                    flags.add(ItemFlag.valueOf(String.valueOf(o)));
                } catch (IllegalArgumentException ignored) {
                }
            }
        }
        unbreakable = Boolean.TRUE.equals(map.get("Unbreakable"));
        if (map.get("custom-model-data") instanceof Number n) {
            customModelData = n.intValue();
        }
        if (map.get("Damage") instanceof Number n) {
            damage = n.intValue();
        }
        if (map.get("repair-cost") instanceof Number n) {
            repairCost = n.intValue();
        }
        if (map.get("PublicBukkitValues") instanceof Map<?, ?> m) {
            pdc = new RzmcPdc(Snbt.compound(String.valueOf(m.get("snbt") == null ? "{}" : m.get("snbt"))), null);
        }
        if (map.get("raw-components") instanceof Map<?, ?> m) {
            for (Map.Entry<?, ?> e : m.entrySet()) {
                raw.put(String.valueOf(e.getKey()), String.valueOf(e.getValue()));
            }
        }
        if (map.get("bag") instanceof Map<?, ?> m) {
            for (Map.Entry<?, ?> e : m.entrySet()) {
                bag.put(String.valueOf(e.getKey()), e.getValue());
            }
        }
    }

    public static RzmcItemMeta deserialize(Map<String, Object> map) {
        return Metas.fromMap(map);
    }

    static Enchantment enchantmentByName(String name) {
        NamespacedKey k = name.contains(":") ? NamespacedKey.fromString(name) : NamespacedKey.minecraft(name.toLowerCase(Locale.ROOT));
        Enchantment e = k == null ? null : Registry.ENCHANTMENT.get(k);
        return e != null ? e : Enchantment.getByName(name);
    }

    static Component parseComponent(String s) {
        if (s.startsWith("{") || s.startsWith("[") || s.startsWith("\"")) {
            try {
                return GSON.deserialize(s);
            } catch (RuntimeException ignored) {
            }
        }
        return LEGACY.deserialize(s);
    }

    void setType(Material m) {
        this.type = m;
    }

    Material type() {
        return type;
    }

    Map<String, Object> bag() {
        return bag;
    }

    @Override
    public Map<String, Object> serialize() {
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("==", "ItemMeta");
        out.put("meta-type", Metas.metaTypeName(this));
        if (customName != null) {
            out.put("display-name", GSON.serialize(customName));
        }
        if (itemName != null) {
            out.put("item-name", GSON.serialize(itemName));
        }
        if (lore != null) {
            List<String> l = new ArrayList<>();
            for (Component c : lore) {
                l.add(GSON.serialize(c));
            }
            out.put("lore", l);
        }
        if (!enchants.isEmpty()) {
            Map<String, Object> e = new LinkedHashMap<>();
            for (Map.Entry<Enchantment, Integer> en : enchants.entrySet()) {
                e.put(en.getKey().getKey().toString(), en.getValue());
            }
            out.put("enchants", e);
        }
        if (!flags.isEmpty()) {
            List<String> f = new ArrayList<>();
            for (ItemFlag fl : flags) {
                f.add(fl.name());
            }
            out.put("ItemFlags", f);
        }
        if (unbreakable) {
            out.put("Unbreakable", true);
        }
        if (customModelData != null) {
            out.put("custom-model-data", customModelData);
        }
        if (damage != null) {
            out.put("Damage", damage);
        }
        if (repairCost != null) {
            out.put("repair-cost", repairCost);
        }
        if (!pdc.isEmpty()) {
            Map<String, Object> p = new LinkedHashMap<>();
            p.put("snbt", Snbt.write(pdc.tags()));
            out.put("PublicBukkitValues", p);
        }
        if (!raw.isEmpty()) {
            out.put("raw-components", new LinkedHashMap<>(raw));
        }
        Map<String, Object> b = new LinkedHashMap<>();
        for (Map.Entry<String, Object> e : bag.entrySet()) {
            if (e.getValue() instanceof String || e.getValue() instanceof Number || e.getValue() instanceof Boolean || e.getValue() instanceof ConfigurationSerializable) {
                b.put(e.getKey(), e.getValue());
            }
        }
        if (!b.isEmpty()) {
            out.put("bag", b);
        }
        return out;
    }

    @Override
    public RzmcItemMeta clone() {
        RzmcItemMeta c = Metas.blank(this);
        c.copyFrom(this);
        return c;
    }

    protected void copyFrom(RzmcItemMeta o) {
        customName = o.customName;
        itemName = o.itemName;
        lore = o.lore == null ? null : new ArrayList<>(o.lore);
        enchants.clear();
        enchants.putAll(o.enchants);
        flags.clear();
        flags.addAll(o.flags);
        unbreakable = o.unbreakable;
        customModelData = o.customModelData;
        damage = o.damage;
        maxDamage = o.maxDamage;
        repairCost = o.repairCost;
        enchantable = o.enchantable;
        maxStack = o.maxStack;
        glint = o.glint;
        hideTooltip = o.hideTooltip;
        glider = o.glider;
        fireResistant = o.fireResistant;
        itemModel = o.itemModel;
        tooltipStyle = o.tooltipStyle;
        rarity = o.rarity;
        canDestroy = new LinkedHashSet<>(o.canDestroy);
        canPlaceOn = new LinkedHashSet<>(o.canPlaceOn);
        attributes = o.attributes == null ? null : HashMultimap.create(o.attributes);
        pdc = o.pdc.copy();
        raw.clear();
        raw.putAll(o.raw);
        bag.clear();
        for (Map.Entry<String, Object> e : o.bag.entrySet()) {
            bag.put(e.getKey(), Bag.copyValue(e.getValue()));
        }
        type = o.type;
    }

    boolean isEmptyMeta() {
        return customName == null && itemName == null && lore == null && enchants.isEmpty() && flags.isEmpty() && !unbreakable && customModelData == null && damage == null && maxDamage == null && repairCost == null && enchantable == null && maxStack == null && glint == null && !hideTooltip && !glider && !fireResistant && itemModel == null && tooltipStyle == null && rarity == null && canDestroy.isEmpty() && canPlaceOn.isEmpty() && (attributes == null || attributes.isEmpty()) && pdc.isEmpty() && raw.isEmpty() && bag.isEmpty();
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof RzmcItemMeta m && serialize().toString().equals(m.serialize().toString());
    }

    @Override
    public int hashCode() {
        return serialize().toString().hashCode();
    }

    @Override
    public boolean hasCustomName() {
        return customName != null;
    }

    @Override
    public Component customName() {
        return customName;
    }

    @Override
    public void customName(Component c) {
        customName = c;
    }

    @Override
    public String getDisplayName() {
        return customName == null ? null : LEGACY.serialize(customName);
    }

    @Override
    public void setDisplayName(String s) {
        customName = s == null ? null : LEGACY.deserialize(s);
    }

    @Override
    public BaseComponent[] getDisplayNameComponent() {
        return customName == null ? new BaseComponent[0] : ComponentSerializer.parse(GSON.serialize(customName));
    }

    @Override
    public void setDisplayNameComponent(BaseComponent[] c) {
        customName = c == null ? null : GSON.deserialize(ComponentSerializer.toString(c));
    }

    @Override
    public boolean hasItemName() {
        return itemName != null;
    }

    @Override
    public Component itemName() {
        return itemName == null ? Component.empty() : itemName;
    }

    @Override
    public void itemName(Component c) {
        itemName = c;
    }

    @Override
    public String getItemName() {
        return itemName == null ? "" : LEGACY.serialize(itemName);
    }

    @Override
    public void setItemName(String s) {
        itemName = s == null ? null : LEGACY.deserialize(s);
    }

    @Override
    public boolean hasLocalizedName() {
        return bag.containsKey("localizedName");
    }

    @Override
    public String getLocalizedName() {
        return (String) bag.getOrDefault("localizedName", "");
    }

    @Override
    public void setLocalizedName(String s) {
        bag.put("localizedName", s);
    }

    @Override
    public boolean hasLore() {
        return lore != null && !lore.isEmpty();
    }

    @Override
    public List<Component> lore() {
        return lore == null ? null : new ArrayList<>(lore);
    }

    @Override
    public void lore(List<? extends Component> l) {
        lore = l == null ? null : new ArrayList<>(l);
    }

    @Override
    public List<String> getLore() {
        if (lore == null) {
            return null;
        }
        List<String> out = new ArrayList<>();
        for (Component c : lore) {
            out.add(LEGACY.serialize(c));
        }
        return out;
    }

    @Override
    public void setLore(List<String> l) {
        if (l == null) {
            lore = null;
            return;
        }
        lore = new ArrayList<>();
        for (String s : l) {
            lore.add(LEGACY.deserialize(s));
        }
    }

    @Override
    public List<BaseComponent[]> getLoreComponents() {
        if (lore == null) {
            return null;
        }
        List<BaseComponent[]> out = new ArrayList<>();
        for (Component c : lore) {
            out.add(ComponentSerializer.parse(GSON.serialize(c)));
        }
        return out;
    }

    @Override
    public void setLoreComponents(List<BaseComponent[]> l) {
        if (l == null) {
            lore = null;
            return;
        }
        lore = new ArrayList<>();
        for (BaseComponent[] c : l) {
            lore.add(GSON.deserialize(ComponentSerializer.toString(c)));
        }
    }

    @Override
    public boolean hasCustomModelData() {
        return customModelData != null;
    }

    @Override
    public int getCustomModelData() {
        if (customModelData == null) {
            throw new IllegalStateException("We don't have CustomModelData! Check hasCustomModelData first!");
        }
        return customModelData;
    }

    @Override
    public void setCustomModelData(Integer v) {
        customModelData = v;
    }

    @Override
    public boolean hasEnchantable() {
        return enchantable != null;
    }

    @Override
    public int getEnchantable() {
        if (enchantable == null) {
            throw new IllegalStateException("We don't have enchantable! Check hasEnchantable first!");
        }
        return enchantable;
    }

    @Override
    public void setEnchantable(Integer v) {
        enchantable = v;
    }

    @Override
    public boolean hasEnchants() {
        return !enchants.isEmpty();
    }

    @Override
    public boolean hasEnchant(Enchantment e) {
        return enchants.containsKey(e);
    }

    @Override
    public int getEnchantLevel(Enchantment e) {
        return enchants.getOrDefault(e, 0);
    }

    @Override
    public Map<Enchantment, Integer> getEnchants() {
        return new LinkedHashMap<>(enchants);
    }

    @Override
    public boolean addEnchant(Enchantment e, int level, boolean ignoreRestrictions) {
        Objects.requireNonNull(e, "Enchantment cannot be null");
        if (!ignoreRestrictions && (level < e.getStartLevel() || level > e.getMaxLevel())) {
            return false;
        }
        Integer old = enchants.put(e, level);
        return old == null || old != level;
    }

    @Override
    public boolean removeEnchant(Enchantment e) {
        return enchants.remove(e) != null;
    }

    @Override
    public void removeEnchantments() {
        enchants.clear();
    }

    @Override
    public boolean hasConflictingEnchant(Enchantment e) {
        for (Enchantment other : enchants.keySet()) {
            if (other.conflictsWith(e)) {
                return true;
            }
        }
        return false;
    }

    @Override
    public void addItemFlags(ItemFlag... f) {
        for (ItemFlag x : f) {
            flags.add(x);
        }
    }

    @Override
    public void removeItemFlags(ItemFlag... f) {
        for (ItemFlag x : f) {
            flags.remove(x);
        }
    }

    @Override
    public Set<ItemFlag> getItemFlags() {
        return EnumSet.copyOf(flags.isEmpty() ? EnumSet.noneOf(ItemFlag.class) : flags);
    }

    @Override
    public boolean hasItemFlag(ItemFlag f) {
        return flags.contains(f);
    }

    @Override
    public boolean isHideTooltip() {
        return hideTooltip;
    }

    @Override
    public void setHideTooltip(boolean b) {
        hideTooltip = b;
    }

    @Override
    public boolean hasTooltipStyle() {
        return tooltipStyle != null;
    }

    @Override
    public NamespacedKey getTooltipStyle() {
        return tooltipStyle;
    }

    @Override
    public void setTooltipStyle(NamespacedKey k) {
        tooltipStyle = k;
    }

    @Override
    public boolean hasItemModel() {
        return itemModel != null;
    }

    @Override
    public NamespacedKey getItemModel() {
        return itemModel;
    }

    @Override
    public void setItemModel(NamespacedKey k) {
        itemModel = k;
    }

    @Override
    public boolean isUnbreakable() {
        return unbreakable;
    }

    @Override
    public void setUnbreakable(boolean b) {
        unbreakable = b;
    }

    @Override
    public boolean hasEnchantmentGlintOverride() {
        return glint != null;
    }

    @Override
    public Boolean getEnchantmentGlintOverride() {
        if (glint == null) {
            throw new IllegalStateException("We don't have enchantment_glint_override! Check hasEnchantmentGlintOverride first!");
        }
        return glint;
    }

    @Override
    public void setEnchantmentGlintOverride(Boolean b) {
        glint = b;
    }

    @Override
    public boolean isGlider() {
        return glider;
    }

    @Override
    public void setGlider(boolean b) {
        glider = b;
    }

    @Override
    public boolean isFireResistant() {
        return fireResistant;
    }

    @Override
    public void setFireResistant(boolean b) {
        fireResistant = b;
    }

    @Override
    public boolean hasMaxStackSize() {
        return maxStack != null;
    }

    @Override
    public int getMaxStackSize() {
        if (maxStack == null) {
            throw new IllegalStateException("We don't have max_stack_size! Check hasMaxStackSize first!");
        }
        return maxStack;
    }

    @Override
    public void setMaxStackSize(Integer v) {
        if (v != null && (v < 1 || v > 99)) {
            throw new IllegalArgumentException("max_stack_size must be between 1 and 99");
        }
        maxStack = v;
    }

    @Override
    public boolean hasRarity() {
        return rarity != null;
    }

    @Override
    public ItemRarity getRarity() {
        if (rarity == null) {
            throw new IllegalStateException("We don't have rarity! Check hasRarity first!");
        }
        return rarity;
    }

    @Override
    public void setRarity(ItemRarity r) {
        rarity = r;
    }

    @Override
    public boolean hasAttributeModifiers() {
        return attributes != null && !attributes.isEmpty();
    }

    @Override
    public Multimap<Attribute, AttributeModifier> getAttributeModifiers() {
        return attributes == null ? null : HashMultimap.create(attributes);
    }

    @Override
    public Multimap<Attribute, AttributeModifier> getAttributeModifiers(EquipmentSlot slot) {
        Multimap<Attribute, AttributeModifier> out = HashMultimap.create();
        if (attributes != null) {
            for (Map.Entry<Attribute, AttributeModifier> e : attributes.entries()) {
                if (e.getValue().getSlotGroup().test(slot)) {
                    out.put(e.getKey(), e.getValue());
                }
            }
        }
        return out;
    }

    @Override
    public Collection<AttributeModifier> getAttributeModifiers(Attribute a) {
        return attributes == null ? null : new ArrayList<>(attributes.get(a));
    }

    @Override
    public boolean addAttributeModifier(Attribute a, AttributeModifier m) {
        if (attributes == null) {
            attributes = HashMultimap.create();
        }
        for (AttributeModifier x : attributes.get(a)) {
            if (x.getKey().equals(m.getKey())) {
                throw new IllegalArgumentException("Cannot register AttributeModifier. Modifier is already applied! " + m);
            }
        }
        return attributes.put(a, m);
    }

    @Override
    public void setAttributeModifiers(Multimap<Attribute, AttributeModifier> m) {
        attributes = m == null ? null : HashMultimap.create(m);
    }

    @Override
    public boolean removeAttributeModifier(Attribute a) {
        return attributes != null && !attributes.removeAll(a).isEmpty();
    }

    @Override
    public boolean removeAttributeModifier(EquipmentSlot slot) {
        if (attributes == null) {
            return false;
        }
        return attributes.entries().removeIf(e -> e.getValue().getSlotGroup().test(slot));
    }

    @Override
    public boolean removeAttributeModifier(Attribute a, AttributeModifier m) {
        return attributes != null && attributes.remove(a, m);
    }

    @Override
    public String getAsString() {
        return ItemCodec.componentsJson(this);
    }

    @Override
    public String getAsComponentString() {
        return ItemCodec.componentsJson(this);
    }

    @Override
    public Set<Material> getCanDestroy() {
        return new LinkedHashSet<>(canDestroy);
    }

    @Override
    public void setCanDestroy(Set<Material> s) {
        canDestroy = s == null ? new LinkedHashSet<>() : new LinkedHashSet<>(s);
    }

    @Override
    public Set<Material> getCanPlaceOn() {
        return new LinkedHashSet<>(canPlaceOn);
    }

    @Override
    public void setCanPlaceOn(Set<Material> s) {
        canPlaceOn = s == null ? new LinkedHashSet<>() : new LinkedHashSet<>(s);
    }

    @Override
    public boolean hasPlaceableKeys() {
        return !canPlaceOn.isEmpty();
    }

    @Override
    public boolean hasDestroyableKeys() {
        return !canDestroy.isEmpty();
    }

    @Override
    public void setVersion(int v) {
    }

    @Override
    public PersistentDataContainer getPersistentDataContainer() {
        return pdc;
    }

    @Override
    public boolean hasDamage() {
        return damage != null && damage > 0;
    }

    @Override
    public boolean hasDamageValue() {
        return damage != null;
    }

    @Override
    public int getDamage() {
        return damage == null ? 0 : damage;
    }

    @Override
    public void setDamage(int d) {
        damage = d;
    }

    @Override
    public void resetDamage() {
        damage = null;
    }

    @Override
    public boolean hasMaxDamage() {
        return maxDamage != null;
    }

    @Override
    public int getMaxDamage() {
        if (maxDamage == null) {
            throw new IllegalStateException("We don't have max_damage! Check hasMaxDamage first!");
        }
        return maxDamage;
    }

    @Override
    public void setMaxDamage(Integer v) {
        maxDamage = v;
    }

    @Override
    public boolean hasRepairCost() {
        return repairCost != null && repairCost > 0;
    }

    @Override
    public int getRepairCost() {
        return repairCost == null ? 0 : repairCost;
    }

    @Override
    public void setRepairCost(int c) {
        repairCost = c;
    }

    @SuppressWarnings("unchecked")
    private <T> T comp(String key, Class<T> type) {
        Object o = bag.get("comp:" + key);
        return o == null ? Components.make(type) : (T) o;
    }

    private void setComp(String key, Object value) {
        if (value == null) {
            bag.remove("comp:" + key);
        } else {
            bag.put("comp:" + key, value);
        }
    }

    @Override
    public boolean hasFood() {
        return bag.containsKey("comp:food");
    }

    @Override
    public org.bukkit.inventory.meta.components.FoodComponent getFood() {
        return comp("food", org.bukkit.inventory.meta.components.FoodComponent.class);
    }

    @Override
    public void setFood(org.bukkit.inventory.meta.components.FoodComponent c) {
        setComp("food", c);
    }

    @Override
    public boolean hasTool() {
        return bag.containsKey("comp:tool");
    }

    @Override
    public org.bukkit.inventory.meta.components.ToolComponent getTool() {
        return comp("tool", org.bukkit.inventory.meta.components.ToolComponent.class);
    }

    @Override
    public void setTool(org.bukkit.inventory.meta.components.ToolComponent c) {
        setComp("tool", c);
    }

    @Override
    public boolean hasEquippable() {
        return bag.containsKey("comp:equippable");
    }

    @Override
    public org.bukkit.inventory.meta.components.EquippableComponent getEquippable() {
        return comp("equippable", org.bukkit.inventory.meta.components.EquippableComponent.class);
    }

    @Override
    public void setEquippable(org.bukkit.inventory.meta.components.EquippableComponent c) {
        setComp("equippable", c);
    }

    @Override
    public boolean hasJukeboxPlayable() {
        return bag.containsKey("comp:jukebox");
    }

    @Override
    public org.bukkit.inventory.meta.components.JukeboxPlayableComponent getJukeboxPlayable() {
        return comp("jukebox", org.bukkit.inventory.meta.components.JukeboxPlayableComponent.class);
    }

    @Override
    public void setJukeboxPlayable(org.bukkit.inventory.meta.components.JukeboxPlayableComponent c) {
        setComp("jukebox", c);
    }

    @Override
    public boolean hasUseCooldown() {
        return bag.containsKey("comp:usecooldown");
    }

    @Override
    public org.bukkit.inventory.meta.components.UseCooldownComponent getUseCooldown() {
        return comp("usecooldown", org.bukkit.inventory.meta.components.UseCooldownComponent.class);
    }

    @Override
    public void setUseCooldown(org.bukkit.inventory.meta.components.UseCooldownComponent c) {
        setComp("usecooldown", c);
    }

    @Override
    public boolean hasUseRemainder() {
        return bag.containsKey("comp:useremainder");
    }

    @Override
    public org.bukkit.inventory.ItemStack getUseRemainder() {
        Object o = bag.get("comp:useremainder");
        return o == null ? null : ((org.bukkit.inventory.ItemStack) o).clone();
    }

    @Override
    public void setUseRemainder(org.bukkit.inventory.ItemStack s) {
        setComp("useremainder", s == null ? null : s.clone());
    }

    @Override
    public boolean hasCustomModelDataComponent() {
        return bag.containsKey("comp:cmd");
    }

    @Override
    public org.bukkit.inventory.meta.components.CustomModelDataComponent getCustomModelDataComponent() {
        return comp("cmd", org.bukkit.inventory.meta.components.CustomModelDataComponent.class);
    }

    @Override
    public void setCustomModelDataComponent(org.bukkit.inventory.meta.components.CustomModelDataComponent c) {
        setComp("cmd", c);
    }

    @Override
    public boolean hasDamageResistant() {
        return bag.containsKey("comp:damageresistant") || bag.containsKey("comp:damageresistanttypes");
    }

    @Override
    public org.bukkit.Tag<org.bukkit.damage.DamageType> getDamageResistant() {
        @SuppressWarnings("unchecked")
        org.bukkit.Tag<org.bukkit.damage.DamageType> t = (org.bukkit.Tag<org.bukkit.damage.DamageType>) bag.get("comp:damageresistant");
        return t;
    }

    @Override
    public void setDamageResistant(org.bukkit.Tag<org.bukkit.damage.DamageType> t) {
        setComp("damageresistant", t);
    }

    @Override
    public io.papermc.paper.registry.set.RegistryKeySet<org.bukkit.damage.DamageType> getDamageResistantTypes() {
        @SuppressWarnings("unchecked")
        io.papermc.paper.registry.set.RegistryKeySet<org.bukkit.damage.DamageType> t = (io.papermc.paper.registry.set.RegistryKeySet<org.bukkit.damage.DamageType>) bag.get("comp:damageresistanttypes");
        return t;
    }

    @Override
    public void setDamageResistantTypes(io.papermc.paper.registry.set.RegistryKeySet<org.bukkit.damage.DamageType> t) {
        setComp("damageresistanttypes", t);
    }

    @Override
    @SuppressWarnings("unchecked")
    public Set<com.destroystokyo.paper.Namespaced> getDestroyableKeys() {
        Object o = bag.get("comp:destroyable");
        return o == null ? new LinkedHashSet<>() : new LinkedHashSet<>((Set<com.destroystokyo.paper.Namespaced>) o);
    }

    @Override
    public void setDestroyableKeys(Collection<com.destroystokyo.paper.Namespaced> keys) {
        setComp("destroyable", keys == null || keys.isEmpty() ? null : new LinkedHashSet<>(keys));
    }

    @Override
    @SuppressWarnings("unchecked")
    public Set<com.destroystokyo.paper.Namespaced> getPlaceableKeys() {
        Object o = bag.get("comp:placeable");
        return o == null ? new LinkedHashSet<>() : new LinkedHashSet<>((Set<com.destroystokyo.paper.Namespaced>) o);
    }

    @Override
    public void setPlaceableKeys(Collection<com.destroystokyo.paper.Namespaced> keys) {
        setComp("placeable", keys == null || keys.isEmpty() ? null : new LinkedHashSet<>(keys));
    }

    @Override
    public org.bukkit.inventory.meta.tags.CustomItemTagContainer getCustomTagContainer() {
        return Components.make(org.bukkit.inventory.meta.tags.CustomItemTagContainer.class);
    }
}
