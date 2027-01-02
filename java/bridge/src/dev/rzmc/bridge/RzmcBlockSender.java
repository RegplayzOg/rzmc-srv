package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenBlockCommandSender;
import java.util.HashSet;
import java.util.Set;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer;
import org.bukkit.Server;
import org.bukkit.block.Block;
import org.bukkit.command.CommandSender;
import org.bukkit.permissions.Permission;
import org.bukkit.permissions.PermissionAttachment;
import org.bukkit.permissions.PermissionAttachmentInfo;
import org.bukkit.plugin.Plugin;

public final class RzmcBlockSender extends GenBlockCommandSender {
    private final String world;
    private final int x;
    private final int y;
    private final int z;
    private final String name;
    final StringBuilder output = new StringBuilder();

    RzmcBlockSender(String world, int x, int y, int z, String name) {
        this.world = world;
        this.x = x;
        this.y = y;
        this.z = z;
        this.name = name;
    }

    private void append(String line) {
        if (output.length() > 0) {
            output.append('\n');
        }
        output.append(line);
    }

    @Override
    public Block getBlock() {
        return Rzmc.world(world).getBlockAt(x, y, z);
    }

    @Override
    public void sendMessage(String message) {
        append(message);
    }

    @Override
    public void sendMessage(String... messages) {
        for (String m : messages) {
            append(m);
        }
    }

    @Override
    public void sendMessage(java.util.UUID id, String message) {
        append(message);
    }

    @Override
    public void sendMessage(java.util.UUID id, String... messages) {
        sendMessage(messages);
    }

    @Override
    public void sendMessage(Component message) {
        append(PlainTextComponentSerializer.plainText().serialize(message));
    }

    @Override
    public Server getServer() {
        return Rzmc.server();
    }

    @Override
    public String getName() {
        return name;
    }

    @Override
    public Component name() {
        return Component.text(name);
    }

    @Override
    public CommandSender.Spigot spigot() {
        return SpigotSenders.of(this);
    }

    @Override
    public boolean isOp() {
        return true;
    }

    @Override
    public void setOp(boolean value) {
        throw new UnsupportedOperationException("Cannot change operator status of a block");
    }

    @Override
    public boolean isPermissionSet(String name) {
        return true;
    }

    @Override
    public boolean isPermissionSet(Permission perm) {
        return true;
    }

    @Override
    public boolean hasPermission(String name) {
        return true;
    }

    @Override
    public boolean hasPermission(Permission perm) {
        return true;
    }

    @Override
    public PermissionAttachment addAttachment(Plugin plugin, String name, boolean value) {
        return new PermissionAttachment(plugin, this);
    }

    @Override
    public PermissionAttachment addAttachment(Plugin plugin) {
        return new PermissionAttachment(plugin, this);
    }

    @Override
    public PermissionAttachment addAttachment(Plugin plugin, String name, boolean value, int ticks) {
        return new PermissionAttachment(plugin, this);
    }

    @Override
    public PermissionAttachment addAttachment(Plugin plugin, int ticks) {
        return new PermissionAttachment(plugin, this);
    }

    @Override
    public void removeAttachment(PermissionAttachment attachment) {
    }

    @Override
    public void recalculatePermissions() {
    }

    @Override
    public Set<PermissionAttachmentInfo> getEffectivePermissions() {
        return new HashSet<>();
    }
}
