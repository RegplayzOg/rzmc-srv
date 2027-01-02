package net.minecraft.world.item.component;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.mojang.authlib.GameProfile;
import java.util.UUID;

public final class ResolvableProfile {
    private final GameProfile profile;
    private final String name;
    private final UUID id;

    private ResolvableProfile(GameProfile profile, String name, UUID id) {
        this.profile = profile;
        this.name = name;
        this.id = id;
    }

    public static ResolvableProfile createResolved(GameProfile profile) {
        return new ResolvableProfile(profile, profile.name(), profile.id());
    }

    public static ResolvableProfile createUnresolved(String name) {
        return new ResolvableProfile(null, name, null);
    }

    public static ResolvableProfile createUnresolved(UUID id) {
        return new ResolvableProfile(null, null, id);
    }

    public JsonObject rzmcJson() {
        JsonObject o = new JsonObject();
        if (name != null) {
            o.addProperty("name", name);
        }
        if (id != null) {
            o.addProperty("id", id.toString());
        }
        if (profile != null) {
            JsonArray props = new JsonArray();
            for (var p : profile.properties().values()) {
                JsonObject po = new JsonObject();
                po.addProperty("name", p.name());
                po.addProperty("value", p.value());
                if (p.signature() != null) {
                    po.addProperty("signature", p.signature());
                }
                props.add(po);
            }
            if (!props.isEmpty()) {
                o.add("properties", props);
            }
        }
        return o;
    }
}
