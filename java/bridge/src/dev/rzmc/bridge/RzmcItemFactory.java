package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenItemFactory;
import net.kyori.adventure.text.event.HoverEvent;
import net.kyori.adventure.text.Component;
import java.util.Locale;
import java.util.function.UnaryOperator;
import org.bukkit.Color;
import org.bukkit.Material;
import org.bukkit.entity.EntityType;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.ItemMeta;

public final class RzmcItemFactory extends GenItemFactory {
    @Override
    public ItemMeta getItemMeta(Material m) {
        if (m == null || m == Material.AIR) {
            return null;
        }
        return Metas.forMaterial(m);
    }

    @Override
    public boolean isApplicable(ItemMeta meta, ItemStack stack) {
        return stack != null && isApplicable(meta, stack.getType());
    }

    @Override
    public boolean isApplicable(ItemMeta meta, Material m) {
        if (m == null || meta == null || !(meta instanceof RzmcItemMeta w)) {
            return false;
        }
        if (m.isAir()) {
            return false;
        }
        if (w.getClass() == RzmcItemMeta.class) {
            return true;
        }
        return Metas.forMaterial(m).getClass() == w.getClass();
    }

    @Override
    public boolean equals(ItemMeta a, ItemMeta b) {
        if (a == b) {
            return true;
        }
        boolean ea = a == null || a instanceof RzmcItemMeta x && x.isEmptyMeta();
        boolean eb = b == null || b instanceof RzmcItemMeta y && y.isEmptyMeta();
        if (ea || eb) {
            return ea && eb;
        }
        return a.equals(b);
    }

    @Override
    public ItemMeta asMetaFor(ItemMeta meta, ItemStack stack) {
        return asMetaFor(meta, stack.getType());
    }

    @Override
    public ItemMeta asMetaFor(ItemMeta meta, Material m) {
        if (!(meta instanceof RzmcItemMeta w)) {
            return null;
        }
        RzmcItemMeta fresh = Metas.forMaterial(m);
        if (fresh.getClass() == w.getClass()) {
            return w.clone();
        }
        fresh.copyFrom(w);
        fresh.setType(m);
        return fresh;
    }

    @Override
    public Color getDefaultLeatherColor() {
        return Color.fromRGB(0xA06540);
    }

    @Override
    public ItemStack createItemStack(String spec) {
        String s = spec.trim();
        String id = s;
        String comps = null;
        int br = s.indexOf('[');
        if (br >= 0) {
            id = s.substring(0, br);
            comps = s.substring(br);
        }
        Material m = Material.matchMaterial(id);
        if (m == null) {
            throw new IllegalArgumentException("Unknown item " + id);
        }
        RzmcItemStack out = new RzmcItemStack(m, 1);
        if (comps != null) {
            Ops.call("item.parse_components", id, comps);
        }
        return out;
    }

    @Override
    public Material getSpawnEgg(EntityType type) {
        if (type == null) {
            return null;
        }
        return Material.getMaterial(type.name().toUpperCase(Locale.ROOT) + "_SPAWN_EGG");
    }

    @Override
    public ItemStack enchantItem(ItemStack stack, int level, boolean allowTreasure) {
        return stack;
    }

    @Override
    public ItemStack enchantItem(org.bukkit.World w, ItemStack stack, int level, boolean allowTreasure) {
        return stack;
    }

    @Override
    public ItemStack enchantItem(org.bukkit.entity.Entity e, ItemStack stack, int level, boolean allowTreasure) {
        return stack;
    }

    @Override
    public String getI18NDisplayName(ItemStack stack) {
        return stack == null ? null : stack.getType().name();
    }

    @Override
    public ItemStack ensureServerConversions(ItemStack stack) {
        return stack;
    }

    @Override
    public HoverEvent<HoverEvent.ShowItem> asHoverEvent(ItemStack stack, UnaryOperator<HoverEvent.ShowItem> op) {
        HoverEvent.ShowItem si = HoverEvent.ShowItem.showItem(stack.getType().getKey(), stack.getAmount());
        return HoverEvent.showItem(op.apply(si));
    }

    @Override
    public Component displayName(ItemStack stack) {
        return stack.displayName();
    }
}
