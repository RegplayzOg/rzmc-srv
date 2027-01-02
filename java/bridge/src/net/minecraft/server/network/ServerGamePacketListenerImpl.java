package net.minecraft.server.network;

import java.util.UUID;
import net.minecraft.network.Connection;
import net.minecraft.network.protocol.Packet;

public class ServerGamePacketListenerImpl {
    public final Connection connection;
    private final UUID id;

    public ServerGamePacketListenerImpl(UUID id, Connection connection) {
        this.id = id;
        this.connection = connection;
    }

    public void send(Packet<?> packet) {
        dev.rzmc.bridge.NmsBridge.send(id, connection.channel, packet);
    }
}
