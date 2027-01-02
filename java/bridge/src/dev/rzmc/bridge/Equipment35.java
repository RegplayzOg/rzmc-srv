package dev.rzmc.bridge;

import java.lang.reflect.Proxy;
import java.util.UUID;
import org.bukkit.entity.LivingEntity;
import org.bukkit.inventory.EquipmentSlot;
import org.bukkit.inventory.ItemStack;

public final class Equipment35 {
    private Equipment35() {
    }

    private static ItemStack get(UUID id, EquipmentSlot slot) {
        String r = Natives.op("entity.equip.get", new String[] {id.toString(), slot.name()});
        if (r == null || r.isEmpty()) {
            return new ItemStack(org.bukkit.Material.AIR);
        }
        ItemStack s = ItemCodec.fromJson(r);
        return s == null ? new ItemStack(org.bukkit.Material.AIR) : s;
    }

    private static void set(UUID id, EquipmentSlot slot, ItemStack item) {
        Natives.op("entity.equip.set", new String[] {id.toString(), slot.name(), item == null || item.getType().isAir() ? "" : ItemCodec.itemJson(item)});
    }

    private static final EquipmentSlot[] ARMOR = {EquipmentSlot.FEET, EquipmentSlot.LEGS, EquipmentSlot.CHEST, EquipmentSlot.HEAD};

    private static EquipmentSlot named(String n) {
        if (n.contains("Helmet") || n.contains("Head")) {
            return EquipmentSlot.HEAD;
        }
        if (n.contains("Chestplate") || n.contains("Chest")) {
            return EquipmentSlot.CHEST;
        }
        if (n.contains("Leggings") || n.contains("Legs")) {
            return EquipmentSlot.LEGS;
        }
        if (n.contains("Boots") || n.contains("Feet")) {
            return EquipmentSlot.FEET;
        }
        if (n.contains("OffHand")) {
            return EquipmentSlot.OFF_HAND;
        }
        if (n.contains("MainHand")) {
            return EquipmentSlot.HAND;
        }
        return null;
    }

    public static org.bukkit.inventory.EntityEquipment of(LivingEntity holder) {
        final UUID id = holder.getUniqueId();
        return (org.bukkit.inventory.EntityEquipment) Proxy.newProxyInstance(Equipment35.class.getClassLoader(), new Class<?>[] {org.bukkit.inventory.EntityEquipment.class}, (p, m, a) -> {
            String n = m.getName();
            switch (n) {
                case "hashCode":
                    return id.hashCode();
                case "equals":
                    return p == a[0];
                case "toString":
                    return "EntityEquipment{" + id + "}";
                case "getHolder":
                    return holder;
                case "getItem":
                    return get(id, (EquipmentSlot) a[0]);
                case "setItem":
                    set(id, (EquipmentSlot) a[0], (ItemStack) a[1]);
                    return null;
                case "getArmorContents": {
                    ItemStack[] out = new ItemStack[4];
                    for (int i = 0; i < 4; i++) {
                        out[i] = get(id, ARMOR[i]);
                    }
                    return out;
                }
                case "setArmorContents": {
                    ItemStack[] in = (ItemStack[]) a[0];
                    for (int i = 0; i < 4; i++) {
                        set(id, ARMOR[i], i < in.length ? in[i] : null);
                    }
                    return null;
                }
                case "clear":
                    for (EquipmentSlot s : EquipmentSlot.values()) {
                        if (hasSlot(s)) {
                            set(id, s, null);
                        }
                    }
                    return null;
                case "getDropChance": {
                    String r = Natives.op("entity.equip.chance", new String[] {id.toString(), ((EquipmentSlot) a[0]).name()});
                    return r == null || r.length() < 2 ? 0.085f : Float.parseFloat(r.substring(1));
                }
                case "setDropChance":
                    Natives.op("entity.equip.set_chance", new String[] {id.toString(), ((EquipmentSlot) a[0]).name(), String.valueOf(a[1])});
                    return null;
                default:
                    break;
            }
            EquipmentSlot slot = named(n.replace("DropChance", ""));
            if (slot != null) {
                if (n.startsWith("get") && n.endsWith("DropChance")) {
                    String r = Natives.op("entity.equip.chance", new String[] {id.toString(), slot.name()});
                    return r == null || r.length() < 2 ? 0.085f : Float.parseFloat(r.substring(1));
                }
                if (n.startsWith("set") && n.endsWith("DropChance")) {
                    Natives.op("entity.equip.set_chance", new String[] {id.toString(), slot.name(), String.valueOf(a[0])});
                    return null;
                }
                if (n.startsWith("get")) {
                    return get(id, slot);
                }
                if (n.startsWith("set")) {
                    set(id, slot, (ItemStack) a[0]);
                    return null;
                }
            }
            return Bag.defaultFor(m.getReturnType());
        });
    }

    private static boolean hasSlot(EquipmentSlot s) {
        return s == EquipmentSlot.HAND || s == EquipmentSlot.OFF_HAND || s == EquipmentSlot.HEAD || s == EquipmentSlot.CHEST || s == EquipmentSlot.LEGS || s == EquipmentSlot.FEET;
    }
}
