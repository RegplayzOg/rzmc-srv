package io.papermc.paper.command.brigadier.argument;

import com.mojang.brigadier.arguments.ArgumentType;

public final class SerializableArgumentMapper {
    private SerializableArgumentMapper() {
    }

    public static boolean canMapToSerializable(ArgumentType<?> type) {
        return false;
    }

    public static ArgumentType<?> serializableOrThrow(ArgumentType<?> type) {
        throw new IllegalArgumentException("No serializable form for argument type " + type);
    }
}
