package dev.rzmc.bridge;

import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.logging.Level;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.format.NamedTextColor;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.command.SimpleCommandMap;
import org.bukkit.command.defaults.BukkitCommand;
import org.bukkit.plugin.Plugin;

public final class Commands {
    private Commands() {
    }

    static CommandSender sender(boolean console, long hi, long lo) {
        return console ? Rzmc.server().console() : Rzmc.player(new UUID(hi, lo));
    }

    static boolean execute(boolean console, long hi, long lo, String label, String[] args) {
        SimpleCommandMap map = Rzmc.server().commandMap();
        Command cmd = map.getCommand(label);
        CommandSender s = sender(console, hi, lo);
        if (cmd == null) {
            return RzmcBrigadier.execute(s, label, args);
        }
        try {
            cmd.execute(s, label, args);
        } catch (Throwable t) {
            s.sendMessage(Component.text("An internal error occurred while attempting to perform this command", NamedTextColor.RED));
            Rzmc.server().getLogger().log(Level.SEVERE, "Unhandled exception executing command '" + label + "'", t);
        }
        return true;
    }

    static String executeBlock(String world, int x, int y, int z, String name, String label, String[] args) {
        RzmcBlockSender s = new RzmcBlockSender(world, x, y, z, name);
        SimpleCommandMap map = Rzmc.server().commandMap();
        Command cmd = map.getCommand(label);
        if (cmd == null) {
            return null;
        }
        boolean ok = false;
        try {
            ok = cmd.execute(s, label, args);
        } catch (Throwable t) {
            Rzmc.server().getLogger().log(Level.SEVERE, "Unhandled exception executing command '" + label + "'", t);
        }
        return (ok ? "1" : "0") + s.output.toString();
    }

    static String[] tab(boolean console, long hi, long lo, String label, String[] args) {
        Command cmd = Rzmc.server().commandMap().getCommand(label);
        if (cmd == null) {
            return RzmcBrigadier.tab(sender(console, hi, lo), label, args);
        }
        try {
            List<String> out = cmd.tabComplete(sender(console, hi, lo), label, args);
            return out == null ? new String[0] : out.toArray(new String[0]);
        } catch (Throwable t) {
            Rzmc.server().getLogger().log(Level.SEVERE, "Unhandled exception during tab completion for command '/" + label + "'", t);
            return new String[0];
        }
    }

    static void installBuiltins(SimpleCommandMap map) {
        for (String n : new String[] {"plugins", "pl", "bukkit:plugins", "bukkit:pl", "version", "ver", "about", "bukkit:version", "bukkit:ver", "bukkit:about", "reload", "rl", "bukkit:reload", "bukkit:rl", "help", "?", "bukkit:help", "bukkit:?"}) {
            map.getKnownCommands().remove(n);
        }
        Command plugins = new PluginsCommand();
        for (String n : new String[] {"plugins", "pl", "bukkit:plugins", "bukkit:pl"}) {
            map.getKnownCommands().put(n, plugins);
        }
        Command version = new VersionCommand();
        for (String n : new String[] {"version", "ver", "about", "bukkit:version", "bukkit:ver", "bukkit:about"}) {
            map.getKnownCommands().put(n, version);
        }
    }

    static final class PluginsCommand extends BukkitCommand {
        PluginsCommand() {
            super("plugins", "Gets a list of plugins running on the server", "/plugins", List.of("pl"));
            setPermission("bukkit.command.plugins");
        }

        @Override
        public boolean execute(CommandSender sender, String label, String[] args) {
            if (!testPermission(sender)) {
                return true;
            }
            sender.sendMessage(Rzmc.pluginManager().pluginsComponent());
            return true;
        }
    }

    static final class VersionCommand extends BukkitCommand {
        VersionCommand() {
            super("version", "Gets the version of this server including any plugins in use", "/version [plugin name]", List.of("ver", "about"));
            setPermission("bukkit.command.version");
        }

        @Override
        public boolean execute(CommandSender sender, String label, String[] args) {
            if (!testPermission(sender)) {
                return true;
            }
            if (args.length == 0) {
                sender.sendMessage(Component.text("This server is running " + Rzmc.server().getName() + " version " + Rzmc.server().getVersion() + " (MC: " + Rzmc.server().getMinecraftVersion() + ")"));
                return true;
            }
            String name = String.join(" ", args);
            Plugin plugin = Rzmc.pluginManager().getPlugin(name);
            if (plugin == null) {
                for (Plugin p : Rzmc.pluginManager().getPlugins()) {
                    if (p.getName().toLowerCase().startsWith(name.toLowerCase())) {
                        plugin = p;
                        break;
                    }
                }
            }
            if (plugin == null) {
                sender.sendMessage(Component.text("This server is not running any plugin by that name.", NamedTextColor.RED));
                sender.sendMessage(Component.text("Use /plugins to get a list of plugins."));
                return true;
            }
            var d = plugin.getPluginMeta();
            sender.sendMessage(Component.text(d.getName(), NamedTextColor.GREEN).append(Component.text(" version ", NamedTextColor.WHITE)).append(Component.text(d.getVersion(), NamedTextColor.GREEN)));
            if (d.getDescription() != null) {
                sender.sendMessage(Component.text(d.getDescription()));
            }
            if (d.getWebsite() != null) {
                sender.sendMessage(Component.text("Website: ", NamedTextColor.WHITE).append(Component.text(d.getWebsite(), NamedTextColor.GREEN)));
            }
            if (!d.getAuthors().isEmpty()) {
                sender.sendMessage(Component.text("Author: ", NamedTextColor.WHITE).append(Component.text(String.join(", ", d.getAuthors()), NamedTextColor.GREEN)));
            }
            return true;
        }

        @Override
        public List<String> tabComplete(CommandSender sender, String alias, String[] args) {
            List<String> out = new ArrayList<>();
            if (args.length == 1) {
                for (Plugin p : Rzmc.pluginManager().getPlugins()) {
                    if (p.getName().toLowerCase().startsWith(args[0].toLowerCase())) {
                        out.add(p.getName());
                    }
                }
            }
            return out;
        }
    }
}
