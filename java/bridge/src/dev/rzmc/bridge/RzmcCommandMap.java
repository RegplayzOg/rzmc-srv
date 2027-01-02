package dev.rzmc.bridge;

import java.util.ArrayList;
import java.util.List;
import org.bukkit.Server;
import org.bukkit.command.Command;
import org.bukkit.command.PluginCommand;
import org.bukkit.command.SimpleCommandMap;
import org.bukkit.plugin.Plugin;

public final class RzmcCommandMap extends SimpleCommandMap {
    private boolean mirror;

    public RzmcCommandMap(Server server) {
        super(server, new java.util.HashMap<>());
    }

    void enableMirror() {
        mirror = true;
    }

    @Override
    public boolean register(String label, String fallbackPrefix, Command command) {
        boolean ok = super.register(label, fallbackPrefix, command);
        if (mirror) {
            String owner = command instanceof PluginCommand pc ? pc.getPlugin().getName() : fallbackPrefix;
            List<String> aliases = new ArrayList<>(command.getAliases());
            Natives.registerCommand(command.getLabel(), owner, nz(command.getDescription()), nz(command.getUsage()), nz(command.getPermission()), aliases.toArray(new String[0]));
        }
        return ok;
    }

    void removeOwnedBy(Plugin plugin) {
        List<String> keys = new ArrayList<>();
        for (var e : getKnownCommands().entrySet()) {
            if (e.getValue() instanceof PluginCommand pc && pc.getPlugin() == plugin) {
                keys.add(e.getKey());
            }
        }
        for (String k : keys) {
            getKnownCommands().remove(k);
        }
        if (mirror) {
            Natives.unregisterCommands(plugin.getName());
        }
    }

    private static String nz(String s) {
        return s == null ? "" : s;
    }
}
