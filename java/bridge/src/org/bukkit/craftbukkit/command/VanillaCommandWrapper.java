package org.bukkit.craftbukkit.command;

import org.bukkit.command.CommandSender;
import org.bukkit.command.defaults.BukkitCommand;

public abstract class VanillaCommandWrapper extends BukkitCommand {
    private VanillaCommandWrapper(String name) {
        super(name);
    }

    public static Object getListener(CommandSender sender) {
        return sender;
    }
}
