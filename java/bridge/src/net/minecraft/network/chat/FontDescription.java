package net.minecraft.network.chat;

import net.minecraft.resources.Identifier;

public interface FontDescription {
    Identifier id();

    record Resource(Identifier id) implements FontDescription {
    }
}
