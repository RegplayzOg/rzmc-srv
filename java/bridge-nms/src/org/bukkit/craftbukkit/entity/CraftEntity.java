package org.bukkit.craftbukkit.entity;

import dev.rzmc.bridge.nms.MirrorBridge;
import net.minecraft.world.entity.Entity;

public abstract class CraftEntity {
    public Entity getHandle() {
        return MirrorBridge.handle(this);
    }
}
