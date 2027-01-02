package net.minecraft.server.level;

import java.util.UUID;
import net.minecraft.network.Connection;
import net.minecraft.server.network.ServerGamePacketListenerImpl;

public class ServerPlayer {
    public ServerGamePacketListenerImpl connection;
    private final UUID id;

    public ServerPlayer(UUID id, Connection connection) {
        this.id = id;
        this.connection = new ServerGamePacketListenerImpl(id, connection);
    }

    public UUID getUUID() {
        return id;
    }
}
