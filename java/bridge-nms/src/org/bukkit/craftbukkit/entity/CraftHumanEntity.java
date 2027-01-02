package org.bukkit.craftbukkit.entity;

import dev.rzmc.bridge.gen.GenPlayer;
import dev.rzmc.bridge.nms.MirrorBridge;
import net.minecraft.world.entity.player.Player;
import org.bukkit.permissions.PermissibleBase;

public abstract class CraftHumanEntity extends GenPlayer {
    protected PermissibleBase perm;

    @Override
    public Player getHandle() {
        return MirrorBridge.handle(this);
    }
}
