package net.minecraft.network.protocol.game;

import dev.rzmc.bridge.Ops;
import java.util.UUID;
import net.minecraft.network.chat.Component;
import net.minecraft.network.protocol.Packet;

public record ClientboundTabListPacket(Component header, Component footer) implements Packet<Object> {
    @Override
    public void rzmcSend(UUID viewer) {
        dev.rzmc.bridge.NmsBridge.emit("nms.tab_header", viewer.toString(), header == null ? "{\"text\":\"\"}" : header.rzmcJson(), footer == null ? "{\"text\":\"\"}" : footer.rzmcJson());
    }
}
