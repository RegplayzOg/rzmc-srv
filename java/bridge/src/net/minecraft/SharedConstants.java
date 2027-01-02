package net.minecraft;

public final class SharedConstants {
    private SharedConstants() {
    }

    public static int getProtocolVersion() {
        return dev.rzmc.bridge.Natives.serverInt(7);
    }
}
