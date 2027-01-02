package net.minecraft.network.protocol.game;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.mojang.authlib.GameProfile;
import com.mojang.authlib.properties.Property;
import dev.rzmc.bridge.Ops;
import java.util.EnumSet;
import java.util.List;
import java.util.UUID;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.RemoteChatSession;
import net.minecraft.network.protocol.Packet;
import net.minecraft.world.level.GameType;

public class ClientboundPlayerInfoUpdatePacket implements Packet<Object> {
    public enum Action {
        ADD_PLAYER,
        INITIALIZE_CHAT,
        UPDATE_GAME_MODE,
        UPDATE_LISTED,
        UPDATE_LATENCY,
        UPDATE_DISPLAY_NAME,
        UPDATE_LIST_ORDER,
        UPDATE_HAT
    }

    public record Entry(UUID profileId, GameProfile profile, boolean listed, int latency, GameType gameMode, Component displayName, boolean showHat, int listOrder, RemoteChatSession.Data chatSession) {
    }

    private final EnumSet<Action> actions;
    private final List<Entry> entries;

    public ClientboundPlayerInfoUpdatePacket(EnumSet<Action> actions, List<Entry> entries) {
        this.actions = actions;
        this.entries = entries;
    }

    public ClientboundPlayerInfoUpdatePacket(EnumSet<Action> actions, Entry entry) {
        this(actions, List.of(entry));
    }

    public EnumSet<Action> actions() {
        return actions;
    }

    public List<Entry> entries() {
        return entries;
    }

    @Override
    public void rzmcSend(UUID viewer) {
        int mask = 0;
        for (Action a : actions) {
            mask |= 1 << a.ordinal();
        }
        JsonArray list = new JsonArray();
        for (Entry e : entries) {
            JsonObject o = new JsonObject();
            o.addProperty("uuid", e.profileId().toString());
            if (e.profile() != null) {
                o.addProperty("name", e.profile().name());
                JsonArray props = new JsonArray();
                for (Property p : e.profile().properties().values()) {
                    JsonObject po = new JsonObject();
                    po.addProperty("name", p.name());
                    po.addProperty("value", p.value());
                    if (p.signature() != null) {
                        po.addProperty("signature", p.signature());
                    }
                    props.add(po);
                }
                o.add("props", props);
            }
            o.addProperty("listed", e.listed());
            o.addProperty("latency", e.latency());
            o.addProperty("gameMode", e.gameMode() == null ? 0 : e.gameMode().getId());
            if (e.displayName() != null) {
                o.addProperty("displayName", e.displayName().rzmcJson());
            }
            o.addProperty("hat", e.showHat());
            o.addProperty("listOrder", e.listOrder());
            list.add(o);
        }
        dev.rzmc.bridge.NmsBridge.emit("nms.tab_info", viewer.toString(), Integer.toString(mask), list.toString());
    }
}
