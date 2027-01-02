package net.minecraft.network.protocol.game;

import com.google.gson.JsonObject;
import dev.rzmc.bridge.Ops;
import java.util.UUID;
import net.minecraft.network.protocol.Packet;
import net.minecraft.world.scores.Objective;

public class ClientboundSetObjectivePacket implements Packet<Object> {
    private final String objectiveName;
    private final int method;
    private final Objective objective;

    public ClientboundSetObjectivePacket(Objective objective, int method) {
        this.objective = objective;
        this.objectiveName = objective.getName();
        this.method = method;
    }

    public String getObjectiveName() {
        return objectiveName;
    }

    public int getMethod() {
        return method;
    }

    @Override
    public void rzmcSend(UUID viewer) {
        JsonObject o = new JsonObject();
        o.addProperty("name", objectiveName);
        o.addProperty("method", method);
        if (method == 0 || method == 2) {
            o.addProperty("display", objective.getDisplayName().rzmcJson());
            o.addProperty("render", objective.getRenderType().ordinal());
            if (objective.numberFormat() instanceof net.minecraft.network.chat.numbers.FixedFormat f) {
                JsonObject nf = new JsonObject();
                nf.addProperty("type", 2);
                nf.addProperty("value", f.value().rzmcJson());
                o.add("format", nf);
            }
        }
        dev.rzmc.bridge.NmsBridge.emit("nms.objective", viewer.toString(), o.toString());
    }
}
