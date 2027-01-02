package dev.rzmc.bridge;

import com.mojang.brigadier.CommandDispatcher;
import com.mojang.brigadier.ParseResults;
import com.mojang.brigadier.exceptions.CommandSyntaxException;
import com.mojang.brigadier.suggestion.Suggestion;
import com.mojang.brigadier.tree.CommandNode;
import com.mojang.brigadier.tree.LiteralCommandNode;
import io.papermc.paper.command.brigadier.BasicCommand;
import io.papermc.paper.command.brigadier.CommandRegistrationFlag;
import io.papermc.paper.command.brigadier.CommandSourceStack;
import io.papermc.paper.command.brigadier.Commands;
import io.papermc.paper.plugin.configuration.PluginMeta;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.ComponentLike;
import net.kyori.adventure.text.format.NamedTextColor;
import org.bukkit.Location;
import org.bukkit.command.CommandSender;
import org.bukkit.entity.Entity;
import org.bukkit.entity.Player;

public final class RzmcBrigadier {
    private static final CommandDispatcher<CommandSourceStack> DISPATCHER = new CommandDispatcher<>();
    private static final Set<String> LABELS = new HashSet<>();

    private RzmcBrigadier() {
    }

    static final class Stack implements CommandSourceStack {
        private final CommandSender sender;
        private final Location location;
        private final Entity executor;

        Stack(CommandSender sender, Location location, Entity executor) {
            this.sender = sender;
            this.location = location;
            this.executor = executor;
        }

        @Override
        public Location getLocation() {
            return location;
        }

        @Override
        public CommandSender getSender() {
            return sender;
        }

        @Override
        public Entity getExecutor() {
            return executor;
        }

        @Override
        public Player getPlayerOrThrow() throws CommandSyntaxException {
            if (sender instanceof Player p) {
                return p;
            }
            throw new com.mojang.brigadier.exceptions.SimpleCommandExceptionType(() -> "A player is required to run this command here").create();
        }

        @Override
        public Entity getEntityOrThrow() throws CommandSyntaxException {
            if (executor != null) {
                return executor;
            }
            throw new com.mojang.brigadier.exceptions.SimpleCommandExceptionType(() -> "An entity is required to run this command here").create();
        }

        @Override
        public CommandSourceStack withLocation(Location l) {
            return new Stack(sender, l, executor);
        }

        @Override
        public CommandSourceStack withExecutor(Entity e) {
            return new Stack(sender, location, e);
        }

        @Override
        public void sendReply(ComponentLike message) {
            sender.sendMessage(message.asComponent());
        }

        @Override
        public void sendSuccess(ComponentLike message, boolean broadcastToAdmins) {
            sender.sendMessage(message.asComponent());
        }

        @Override
        public void sendFailure(ComponentLike message) {
            sender.sendMessage(message.asComponent().colorIfAbsent(NamedTextColor.RED));
        }
    }

    static final class Registrar implements Commands {
        private final String plugin;

        Registrar(String plugin) {
            this.plugin = plugin;
        }

        @Override
        public CommandDispatcher<CommandSourceStack> getDispatcher() {
            return DISPATCHER;
        }

        @Override
        public Set<String> register(LiteralCommandNode<CommandSourceStack> node, String description, Collection<String> aliases) {
            return doRegister(plugin, node, description, aliases);
        }

        @Override
        public Set<String> register(PluginMeta meta, LiteralCommandNode<CommandSourceStack> node, String description, Collection<String> aliases) {
            return doRegister(meta.getName(), node, description, aliases);
        }

        @Override
        public Set<String> registerWithFlags(PluginMeta meta, LiteralCommandNode<CommandSourceStack> node, String description, Collection<String> aliases, Set<CommandRegistrationFlag> flags) {
            return doRegister(meta.getName(), node, description, aliases);
        }

        @Override
        public Set<String> register(String label, String description, Collection<String> aliases, BasicCommand command) {
            return doRegister(plugin, basic(label, command), description, aliases);
        }

        @Override
        public Set<String> register(PluginMeta meta, String label, String description, Collection<String> aliases, BasicCommand command) {
            return doRegister(meta.getName(), basic(label, command), description, aliases);
        }
    }

    static LiteralCommandNode<CommandSourceStack> basic(String label, BasicCommand command) {
        return Commands.literal(label)
            .requires(s -> command.canUse(s.getSender()) && (command.permission() == null || s.getSender().hasPermission(command.permission())))
            .executes(ctx -> {
                command.execute(ctx.getSource(), new String[0]);
                return 1;
            })
            .then(Commands.argument("args", com.mojang.brigadier.arguments.StringArgumentType.greedyString())
                .suggests((ctx, builder) -> {
                    String[] args = ctx.getInput().substring(ctx.getInput().indexOf(' ') + 1).split(" ", -1);
                    for (String s : command.suggest(ctx.getSource(), args)) {
                        builder.suggest(s);
                    }
                    return builder.buildFuture();
                })
                .executes(ctx -> {
                    String raw = com.mojang.brigadier.arguments.StringArgumentType.getString(ctx, "args");
                    command.execute(ctx.getSource(), raw.split(" "));
                    return 1;
                }))
            .build();
    }

    private static Set<String> doRegister(String owner, LiteralCommandNode<CommandSourceStack> node, String description, Collection<String> aliases) {
        Set<String> out = new HashSet<>();
        DISPATCHER.getRoot().addChild(node);
        out.add(node.getLiteral());
        List<String> aliasList = new ArrayList<>();
        for (String a : aliases) {
            DISPATCHER.getRoot().addChild(com.mojang.brigadier.builder.LiteralArgumentBuilder.<CommandSourceStack>literal(a).requires(node.getRequirement()).redirect(node).build());
            out.add(a);
            aliasList.add(a);
        }
        synchronized (LABELS) {
            LABELS.add(node.getLiteral());
        }
        Natives.registerCommand(node.getLiteral(), owner, description == null ? "" : description, "/" + node.getLiteral(), "", aliasList.toArray(new String[0]));
        return out;
    }

    static boolean knows(String label) {
        return DISPATCHER.getRoot().getChild(label) != null;
    }

    static boolean execute(CommandSender sender, String label, String[] args) {
        if (!knows(label)) {
            return false;
        }
        Location loc = sender instanceof Entity e ? e.getLocation() : null;
        CommandSourceStack source = new Stack(sender, loc, sender instanceof Entity e ? e : null);
        String input = args.length == 0 ? label : label + " " + String.join(" ", args);
        try {
            DISPATCHER.execute(input, source);
        } catch (CommandSyntaxException e) {
            sender.sendMessage(Component.text(e.getMessage(), NamedTextColor.RED));
        }
        return true;
    }

    static String[] tab(CommandSender sender, String label, String[] args) {
        if (!knows(label)) {
            return new String[0];
        }
        Location loc = sender instanceof Entity e ? e.getLocation() : null;
        CommandSourceStack source = new Stack(sender, loc, sender instanceof Entity e ? e : null);
        String input = args.length == 0 ? label + " " : label + " " + String.join(" ", args);
        ParseResults<CommandSourceStack> parse = DISPATCHER.parse(input, source);
        try {
            List<String> out = new ArrayList<>();
            for (Suggestion s : DISPATCHER.getCompletionSuggestions(parse).get().getList()) {
                out.add(s.getText());
            }
            return out.toArray(new String[0]);
        } catch (Exception e) {
            return new String[0];
        }
    }

    static CommandNode<CommandSourceStack> root() {
        return DISPATCHER.getRoot();
    }
}
