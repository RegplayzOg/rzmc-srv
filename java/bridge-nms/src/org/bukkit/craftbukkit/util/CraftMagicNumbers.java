package org.bukkit.craftbukkit.util;

import dev.rzmc.bridge.Materials;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.block.Block;
import org.bukkit.Material;

public final class CraftMagicNumbers {
    private CraftMagicNumbers() {
    }

    public static Material getMaterial(Item item) {
        return Materials.fromKey(BuiltInRegistries.ITEM.getKey(item).toString());
    }

    public static Material getMaterial(Block block) {
        return Materials.fromKey(BuiltInRegistries.BLOCK.getKey(block).toString());
    }

    public static Item getItem(Material material) {
        return BuiltInRegistries.ITEM.getValue(Identifier.parse(Materials.toKey(material)));
    }

    public static Block getBlock(Material material) {
        return BuiltInRegistries.BLOCK.getValue(Identifier.parse(Materials.toKey(material)));
    }
}
