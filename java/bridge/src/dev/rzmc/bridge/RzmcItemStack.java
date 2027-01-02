package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenItemStack;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import net.kyori.adventure.text.Component;
import org.bukkit.Material;
import org.bukkit.enchantments.Enchantment;
import org.bukkit.inventory.ItemFlag;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.Damageable;
import org.bukkit.inventory.meta.ItemMeta;
import org.bukkit.persistence.PersistentDataContainer;

public final class RzmcItemStack extends GenItemStack {
    private Material type;
    private int amount;
    private RzmcItemMeta meta;

    public RzmcItemStack(Material type, int amount) {
        this.type = type;
        this.amount = amount;
    }

    void setMetaDirect(RzmcItemMeta m) {
        this.meta = m;
    }

    RzmcItemMeta metaDirect() {
        return meta;
    }

    @Override
    public Material getType() {
        return type;
    }

    @Override
    public void setType(Material type) {
        this.type = type;
        if (meta != null) {
            if (!Metas.forMaterial(type).getClass().isInstance(meta) && Metas.interfaceFor(type) != null) {
                RzmcItemMeta fresh = Metas.forMaterial(type);
                fresh.copyFrom(meta);
                fresh.setType(type);
                meta = fresh;
            } else {
                meta.setType(type);
            }
        }
    }

    @Override
    public ItemStack withType(Material type) {
        RzmcItemStack s = new RzmcItemStack(type, amount);
        if (meta != null) {
            s.setItemMeta(meta);
        }
        return s;
    }

    @Override
    public int getAmount() {
        return amount;
    }

    @Override
    public void setAmount(int amount) {
        this.amount = amount;
    }

    @Override
    public int getMaxStackSize() {
        if (meta != null && meta.hasMaxStackSize()) {
            return meta.getMaxStackSize();
        }
        return type.getMaxStackSize();
    }

    @Override
    public boolean isEmpty() {
        return type.isAir() || amount <= 0;
    }

    @Override
    public short getDurability() {
        return meta == null ? 0 : (short) meta.getDamage();
    }

    @Override
    public void setDurability(short durability) {
        ItemMeta m = getItemMeta();
        if (m instanceof Damageable d) {
            d.setDamage(durability);
            setItemMeta(m);
        }
    }

    @Override
    public boolean hasItemMeta() {
        return meta != null && !meta.isEmptyMeta();
    }

    @Override
    public ItemMeta getItemMeta() {
        if (meta != null) {
            return meta.clone();
        }
        return Metas.forMaterial(type);
    }

    @Override
    public boolean setItemMeta(ItemMeta itemMeta) {
        if (itemMeta == null) {
            meta = null;
            return true;
        }
        if (!(itemMeta instanceof RzmcItemMeta w)) {
            return false;
        }
        if (type.isAir()) {
            return false;
        }
        RzmcItemMeta c = w.clone();
        c.setType(type);
        meta = c.isEmptyMeta() ? null : c;
        return true;
    }

    @Override
    public boolean isSimilar(ItemStack other) {
        if (other == null) {
            return false;
        }
        if (other == this) {
            return true;
        }
        if (other.getType() != type) {
            return false;
        }
        boolean a = hasItemMeta();
        boolean b = other.hasItemMeta();
        if (!a && !b) {
            return true;
        }
        return a == b && meta.equals(other.getItemMeta());
    }

    @Override
    public ItemStack clone() {
        RzmcItemStack s = new RzmcItemStack(type, amount);
        s.meta = meta == null ? null : meta.clone();
        return s;
    }

    @Override
    public ItemStack asOne() {
        return asQuantity(1);
    }

    @Override
    public ItemStack asQuantity(int quantity) {
        RzmcItemStack s = (RzmcItemStack) clone();
        s.amount = quantity;
        return s;
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof ItemStack s && s.getAmount() == amount && isSimilar(s);
    }

    @Override
    public int hashCode() {
        int h = type.hashCode() * 31 + amount;
        return meta == null ? h : h * 31 + meta.hashCode();
    }

    @Override
    public String toString() {
        return "ItemStack{" + type + " x " + amount + (hasItemMeta() ? ", " + meta.serialize().get("meta-type") + "_META:" + meta.serialize() : "") + "}";
    }

    @Override
    public Map<String, Object> serialize() {
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("v", Rzmc.dataVersion());
        out.put("type", type.name());
        if (amount != 1) {
            out.put("amount", amount);
        }
        if (hasItemMeta()) {
            out.put("meta", meta);
        }
        return out;
    }

    @Override
    public boolean containsEnchantment(Enchantment e) {
        return meta != null && meta.hasEnchant(e);
    }

    @Override
    public int getEnchantmentLevel(Enchantment e) {
        return meta == null ? 0 : meta.getEnchantLevel(e);
    }

    @Override
    public Map<Enchantment, Integer> getEnchantments() {
        return meta == null ? new LinkedHashMap<>() : meta.getEnchants();
    }

    @Override
    public void addUnsafeEnchantment(Enchantment e, int level) {
        ensureMeta().addEnchant(e, level, true);
    }

    @Override
    public void addUnsafeEnchantments(Map<Enchantment, Integer> m) {
        for (Map.Entry<Enchantment, Integer> e : m.entrySet()) {
            addUnsafeEnchantment(e.getKey(), e.getValue());
        }
    }

    @Override
    public void addEnchantment(Enchantment e, int level) {
        if (level < e.getStartLevel() || level > e.getMaxLevel()) {
            throw new IllegalArgumentException("Enchantment level is either too low or too high (given " + level + ", bounds are " + e.getStartLevel() + " to " + e.getMaxLevel() + ")");
        }
        if (!e.canEnchantItem(this)) {
            throw new IllegalArgumentException("Specified enchantment cannot be applied to this itemstack");
        }
        addUnsafeEnchantment(e, level);
    }

    @Override
    public void addEnchantments(Map<Enchantment, Integer> m) {
        for (Map.Entry<Enchantment, Integer> e : m.entrySet()) {
            addEnchantment(e.getKey(), e.getValue());
        }
    }

    @Override
    public int removeEnchantment(Enchantment e) {
        if (meta == null) {
            return 0;
        }
        int level = meta.getEnchantLevel(e);
        meta.removeEnchant(e);
        if (meta.isEmptyMeta()) {
            meta = null;
        }
        return level;
    }

    @Override
    public void removeEnchantments() {
        if (meta != null) {
            meta.removeEnchantments();
            if (meta.isEmptyMeta()) {
                meta = null;
            }
        }
    }

    private RzmcItemMeta ensureMeta() {
        if (meta == null) {
            meta = Metas.forMaterial(type);
        }
        return meta;
    }

    @Override
    public Component displayName() {
        Component n = meta != null && meta.hasCustomName() ? meta.customName() : Component.translatable(type.translationKey());
        return Component.text().append(Component.text("[")).append(n).append(Component.text("]")).build();
    }

    @Override
    public Component effectiveName() {
        if (meta != null && meta.hasCustomName()) {
            return meta.customName();
        }
        if (meta != null && meta.hasItemName()) {
            return meta.itemName();
        }
        return Component.translatable(type.translationKey());
    }

    @Override
    public List<String> getLore() {
        return meta == null ? null : meta.getLore();
    }

    @Override
    public List<Component> lore() {
        return meta == null ? null : meta.lore();
    }

    @Override
    public void setLore(List<String> lore) {
        ensureMeta().setLore(lore);
        if (meta.isEmptyMeta()) {
            meta = null;
        }
    }

    @Override
    public void lore(List<? extends Component> lore) {
        ensureMeta().lore(lore);
        if (meta.isEmptyMeta()) {
            meta = null;
        }
    }

    @Override
    public void addItemFlags(ItemFlag... flags) {
        ensureMeta().addItemFlags(flags);
    }

    @Override
    public void removeItemFlags(ItemFlag... flags) {
        if (meta != null) {
            meta.removeItemFlags(flags);
        }
    }

    @Override
    public Set<ItemFlag> getItemFlags() {
        return meta == null ? java.util.EnumSet.noneOf(ItemFlag.class) : meta.getItemFlags();
    }

    @Override
    public boolean hasItemFlag(ItemFlag f) {
        return meta != null && meta.hasItemFlag(f);
    }

    @Override
    public PersistentDataContainer getPersistentDataContainer() {
        return ensureMeta().getPersistentDataContainer();
    }

    @Override
    public boolean editPersistentDataContainer(java.util.function.Consumer<PersistentDataContainer> c) {
        c.accept(ensureMeta().getPersistentDataContainer());
        return true;
    }

    @Override
    public String translationKey() {
        return type.translationKey();
    }

    @Override
    public String getTranslationKey() {
        return type.translationKey();
    }

    @Override
    public ItemStack add() {
        return add(1);
    }

    @Override
    public ItemStack add(int n) {
        amount += n;
        return this;
    }

    @Override
    public ItemStack subtract() {
        return subtract(1);
    }

    @Override
    public ItemStack subtract(int n) {
        amount -= n;
        return this;
    }

    @Override
    public ItemStack ensureServerConversions() {
        return this;
    }

    @Override
    public io.papermc.paper.inventory.ItemRarity getRarity() {
        if (meta != null && meta.hasRarity()) {
            return io.papermc.paper.inventory.ItemRarity.valueOf(meta.getRarity().name());
        }
        return io.papermc.paper.inventory.ItemRarity.COMMON;
    }
}
