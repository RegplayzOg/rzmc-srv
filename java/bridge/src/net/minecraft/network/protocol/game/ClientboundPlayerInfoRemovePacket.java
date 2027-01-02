package net.minecraft.network.protocol.game;

import dev.rzmc.bridge.Ops;
import java.util.List;
import java.util.UUID;
import net.minecraft.network.protocol.Packet;

public record ClientboundPlayerInfoRemovePacket(List<UUID> profileIds) implements Packet<Object> {
    @Override
    public void rzmcSend(UUID viewer) {
        String[] args = new String[profileIds.size() + 1];
        args[0] = viewer.toString();
        for (int i = 0; i < profileIds.size(); i++) {
            args[i + 1] = profileIds.get(i).toString();
        }
        dev.rzmc.bridge.NmsBridge.emit("nms.tab_remove", args);
    }
}
