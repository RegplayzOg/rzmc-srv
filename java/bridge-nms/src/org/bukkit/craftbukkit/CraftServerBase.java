package org.bukkit.craftbukkit;

import dev.rzmc.bridge.gen.GenServer;
import dev.rzmc.bridge.nms.VanillaBoot;
import net.minecraft.server.dedicated.DedicatedServer;

public abstract class CraftServerBase extends GenServer {
    public DedicatedServer console;

    public DedicatedServer getServer() {
        return VanillaBoot.server();
    }
}
