package dev.rzmc.bridge;

import net.kyori.adventure.text.serializer.gson.GsonComponentSerializer;
import net.md_5.bungee.api.chat.BaseComponent;
import org.bukkit.command.CommandSender;

final class SpigotSenders {
    private SpigotSenders() {
    }

    static CommandSender.Spigot of(CommandSender sender) {
        return new CommandSender.Spigot() {
            @Override
            public void sendMessage(BaseComponent component) {
                deliver(sender, component);
            }

            @Override
            public void sendMessage(BaseComponent... components) {
                deliver(sender, components);
            }

            @Override
            public void sendMessage(java.util.UUID id, BaseComponent component) {
                deliver(sender, component);
            }

            @Override
            public void sendMessage(java.util.UUID id, BaseComponent... components) {
                deliver(sender, components);
            }
        };
    }

    static String json(BaseComponent... components) {
        if (components.length == 1 && !components[0].getClass().getName().startsWith("net.md_5.")) {
            return net.md_5.bungee.chat.VersionedComponentSerializer.forVersion(net.md_5.bungee.chat.ChatVersion.V1_21_5).toString(components[0]);
        }
        return net.md_5.bungee.chat.ComponentSerializer.toString(components);
    }

    private static void deliver(CommandSender sender, BaseComponent... components) {
        if (components != null && components.length > 0) {
            sender.sendMessage(GsonComponentSerializer.gson().deserialize(json(components)));
        }
    }
}
