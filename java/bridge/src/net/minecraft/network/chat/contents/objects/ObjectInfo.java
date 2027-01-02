package net.minecraft.network.chat.contents.objects;

import com.google.gson.JsonObject;

public interface ObjectInfo {
    void rzmcWrite(JsonObject into);
}
