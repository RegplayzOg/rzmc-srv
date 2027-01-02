package net.minecraft.network.protocol;

import java.util.UUID;

public interface Packet<T> {
    void rzmcSend(UUID viewer);
}
