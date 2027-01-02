package net.minecraft.network.protocol.game;

import com.google.gson.JsonObject;
import dev.rzmc.bridge.Ops;
import java.util.Optional;
import java.util.UUID;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.numbers.NumberFormat;
import net.minecraft.network.protocol.Packet;

public class ClientboundSetScorePacket implements Packet<Object> {
    private final String owner;
    private final String objectiveName;
    private final int score;
    private final Optional<Component> display;
    private final Optional<NumberFormat> numberFormat;

    public ClientboundSetScorePacket(String owner, String objectiveName, int score, Optional<Component> display, Optional<NumberFormat> numberFormat) {
        this.owner = owner;
        this.objectiveName = objectiveName;
        this.score = score;
        this.display = display;
        this.numberFormat = numberFormat;
    }

    public String owner() {
        return owner;
    }

    public String objectiveName() {
        return objectiveName;
    }

    public int score() {
        return score;
    }

    @Override
    public void rzmcSend(UUID viewer) {
        JsonObject o = new JsonObject();
        o.addProperty("holder", owner);
        o.addProperty("objective", objectiveName);
        o.addProperty("value", score);
        if (display.isPresent()) {
            o.addProperty("display", display.get().rzmcJson());
        }
        if (numberFormat.isPresent() && numberFormat.get() instanceof net.minecraft.network.chat.numbers.FixedFormat f) {
            JsonObject nf = new JsonObject();
            nf.addProperty("type", 2);
            nf.addProperty("value", f.value().rzmcJson());
            o.add("format", nf);
        }
        dev.rzmc.bridge.NmsBridge.emit("nms.score", viewer.toString(), o.toString());
    }
}
