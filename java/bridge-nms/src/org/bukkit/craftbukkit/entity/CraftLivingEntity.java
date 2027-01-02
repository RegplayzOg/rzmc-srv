package org.bukkit.craftbukkit.entity;

import dev.rzmc.bridge.nms.MirrorBridge;
import net.minecraft.world.entity.LivingEntity;

public abstract class CraftLivingEntity extends CraftEntity {
    @Override
    public LivingEntity getHandle() {
        return MirrorBridge.handle(this);
    }
}
