package net.minecraft.network.chat;

import net.minecraft.network.chat.contents.objects.ObjectInfo;

public interface Component {
    String rzmcJson();

    static MutableComponent literal(String text) {
        return new MutableComponent(MutableComponent.LITERAL, text, null);
    }

    static MutableComponent translatable(String key) {
        return new MutableComponent(MutableComponent.TRANSLATABLE, key, null);
    }

    static MutableComponent keybind(String key) {
        return new MutableComponent(MutableComponent.KEYBIND, key, null);
    }

    static MutableComponent object(ObjectInfo info) {
        return new MutableComponent(MutableComponent.OBJECT, "", info);
    }
}
