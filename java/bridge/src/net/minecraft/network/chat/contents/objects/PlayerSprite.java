package net.minecraft.network.chat.contents.objects;

import com.google.gson.JsonObject;
import net.minecraft.world.item.component.ResolvableProfile;

public record PlayerSprite(ResolvableProfile player, boolean hat) implements ObjectInfo {
    @Override
    public void rzmcWrite(JsonObject into) {
        into.addProperty("object", "player");
        into.add("player", player.rzmcJson());
        into.addProperty("hat", hat);
    }
}
