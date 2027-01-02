package dev.rzmc.bridge;

import java.util.Map;
import org.bukkit.Material;
import org.bukkit.inventory.ItemStack;

public final class Items {
    private Items() {
    }

    public static ItemStack deserialize(Map<String, Object> args) {
        int version = args.containsKey("v") ? ((Number) args.get("v")).intValue() : -1;
        Material type = Material.getMaterial((String) args.get("type"), false);
        if (type == null || type.name().startsWith("LEGACY_")) {
            Material legacy = Material.getMaterial((String) args.get("type"), true);
            if (legacy != null) {
                type = legacy;
            }
        }
        if (type == null) {
            throw new IllegalArgumentException("Unknown material " + args.get("type"));
        }
        int amount = args.containsKey("amount") ? ((Number) args.get("amount")).intValue() : 1;
        short damage = args.containsKey("damage") ? ((Number) args.get("damage")).shortValue() : 0;
        if (version < 0 || version < 1450 || type.name().startsWith("LEGACY_")) {
            type = Legacy.fromLegacy(type, (byte) damage);
        }
        RzmcItemStack stack = new RzmcItemStack(type, amount);
        Object meta = args.get("meta");
        if (meta instanceof Map<?, ?> m) {
            @SuppressWarnings("unchecked")
            Map<String, Object> mm = (Map<String, Object>) m;
            meta = Metas.fromMap(mm);
        }
        if (meta instanceof RzmcItemMeta wm) {
            stack.setItemMeta(wm);
        }
        if (damage != 0 && !type.name().startsWith("LEGACY_") && type.getMaxDurability() > 0) {
            stack.setDurability(damage);
        }
        return stack;
    }
}
