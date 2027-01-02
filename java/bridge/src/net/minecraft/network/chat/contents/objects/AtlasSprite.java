package net.minecraft.network.chat.contents.objects;

import com.google.gson.JsonObject;
import net.minecraft.resources.Identifier;

public record AtlasSprite(Identifier atlas, Identifier sprite) implements ObjectInfo {
    @Override
    public void rzmcWrite(JsonObject into) {
        into.addProperty("object", "atlas");
        into.addProperty("atlas", atlas.toString());
        into.addProperty("sprite", sprite.toString());
    }
}
