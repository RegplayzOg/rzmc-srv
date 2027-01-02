package org.bukkit.craftbukkit.inventory;

import com.google.gson.JsonParser;
import com.mojang.serialization.JsonOps;
import dev.rzmc.bridge.ItemCodec;
import dev.rzmc.bridge.nms.VanillaBoot;
import net.minecraft.resources.RegistryOps;
import net.minecraft.world.item.ItemStack;
import org.bukkit.Material;

public final class CraftItemStack {
    private CraftItemStack() {
    }

    private static RegistryOps<com.google.gson.JsonElement> ops() {
        return VanillaBoot.server().registryAccess().createSerializationContext(JsonOps.INSTANCE);
    }

    public static ItemStack asNMSCopy(org.bukkit.inventory.ItemStack stack) {
        if (stack == null || stack.getType().isAir() || stack.getAmount() <= 0) {
            return ItemStack.EMPTY;
        }
        return ItemStack.CODEC.parse(ops(), JsonParser.parseString(ItemCodec.itemJson(stack))).getOrThrow();
    }

    public static org.bukkit.inventory.ItemStack asBukkitCopy(ItemStack stack) {
        if (stack == null || stack.isEmpty()) {
            return new org.bukkit.inventory.ItemStack(Material.AIR);
        }
        return ItemCodec.fromJson(ItemStack.CODEC.encodeStart(ops(), stack).getOrThrow().toString());
    }
}
