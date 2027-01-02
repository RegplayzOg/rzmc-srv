package net.minecraft.network.protocol.game;

import dev.rzmc.bridge.Ops;
import java.util.UUID;
import net.minecraft.network.protocol.Packet;
import net.minecraft.world.scores.DisplaySlot;
import net.minecraft.world.scores.Objective;

public class ClientboundSetDisplayObjectivePacket implements Packet<Object> {
    private final DisplaySlot slot;
    private final String objectiveName;

    public ClientboundSetDisplayObjectivePacket(DisplaySlot slot, Objective objective) {
        this.slot = slot;
        this.objectiveName = objective == null ? "" : objective.getName();
    }

    public DisplaySlot getSlot() {
        return slot;
    }

    public String getObjectiveName() {
        return objectiveName;
    }

    @Override
    public void rzmcSend(UUID viewer) {
        dev.rzmc.bridge.NmsBridge.emit("nms.display_objective", viewer.toString(), Integer.toString(slot.ordinal()), objectiveName);
    }
}
