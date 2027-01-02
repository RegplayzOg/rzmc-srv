package net.minecraft.network.chat;

import java.util.UUID;

public class RemoteChatSession {
    public record Data(UUID sessionId, byte[] publicKey) {
    }
}
