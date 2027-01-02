package dev.rzmc.bridge;

import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.Collection;
import org.bukkit.entity.Player;

public final class Channels {
    private Channels() {
    }

    public static byte[] encodeList(Collection<String> channels) {
        return String.join("\0", channels).getBytes(StandardCharsets.UTF_8);
    }

    public static void announce(Player player) {
        Collection<String> incoming = Rzmc.server().getMessenger().getIncomingChannels();
        if (incoming.isEmpty()) {
            return;
        }
        Ops.call("player.plugin_message", player.getUniqueId().toString(), "minecraft:register", Base64.getEncoder().encodeToString(encodeList(incoming)));
    }
}
