package net.minecraft.network.protocol.game;

import dev.rzmc.bridge.Ops;
import java.util.UUID;
import net.minecraft.network.protocol.Packet;

public record ClientboundResetScorePacket(String owner, String objectiveName) implements Packet<Object> {
    @Override
    public void rzmcSend(UUID viewer) {
        dev.rzmc.bridge.NmsBridge.emit("nms.reset_score", viewer.toString(), owner, objectiveName == null ? "" : objectiveName);
    }
}
