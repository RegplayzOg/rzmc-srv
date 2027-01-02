package dev.rzmc.bridge;

import com.destroystokyo.paper.event.player.PlayerConnectionCloseEvent;
import com.destroystokyo.paper.profile.PlayerProfile;
import io.papermc.paper.connection.PlayerConfigurationConnection;
import io.papermc.paper.event.connection.configuration.AsyncPlayerConnectionConfigureEvent;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;
import java.net.InetSocketAddress;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import net.kyori.adventure.audience.Audience;
import net.kyori.adventure.dialog.DialogLike;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.serializer.gson.GsonComponentSerializer;
import org.bukkit.Bukkit;

final class RzmcConfiguration {
    private static final Map<String, State> STATES = new ConcurrentHashMap<>();

    private static final class State implements InvocationHandler {
        private final String id;
        private final UUID uuid;
        private final PlayerProfile profile;
        private final InetSocketAddress address;
        private final String host;
        private final String brand;
        private final PlayerConfigurationConnection connection;
        private final Audience audience;
        private volatile boolean connected = true;

        State(String[] args) {
            id = args[0];
            uuid = UUID.fromString(args[1]);
            profile = new RzmcProfile(uuid, args[2]);
            address = new InetSocketAddress(args[3], Integer.parseInt(args[4]));
            int end = args[5].indexOf('\0');
            host = end < 0 ? args[5] : args[5].substring(0, end);
            brand = args[6].isEmpty() ? null : args[6];
            connection = (PlayerConfigurationConnection) Proxy.newProxyInstance(
                    PlayerConfigurationConnection.class.getClassLoader(), new Class<?>[] {PlayerConfigurationConnection.class}, this);
            audience = new Audience() {
                @Override
                public void showDialog(DialogLike dialog) {
                    Natives.op("config.show_dialog", new String[] {id, RzmcDialogs.inlineSnbt(dialog)});
                }

                @Override
                public void closeDialog() {
                    Natives.op("config.clear_dialog", new String[] {id});
                }
            };
        }

        @Override
        public Object invoke(Object proxy, java.lang.reflect.Method method, Object[] a) throws Throwable {
            return switch (method.getName()) {
                case "equals" -> proxy == a[0];
                case "hashCode" -> System.identityHashCode(proxy);
                case "toString" -> "PlayerConfigurationConnection[" + profile.getName() + "]";
                case "getAudience" -> audience;
                case "getProfile" -> profile;
                case "getAddress", "getClientAddress" -> address;
                case "getVirtualHost" -> InetSocketAddress.createUnresolved(host, Bukkit.getPort());
                case "getClientBrandName" -> brand;
                case "isConnected" -> connected;
                case "isTransferred" -> false;
                case "getListeningPluginChannels" -> Set.of();
                case "disconnect" -> {
                    Natives.op("config.disconnect", new String[] {id, GsonComponentSerializer.gson().serialize((Component) a[0])});
                    yield null;
                }
                default -> {
                    if (method.isDefault()) {
                        yield InvocationHandler.invokeDefault(proxy, method, a);
                    }
                    if (method.getReturnType() == void.class) {
                        Missing.hit("configuration connection " + method.getName());
                        yield null;
                    }
                    yield Bag.defaultFor(method.getReturnType());
                }
            };
        }
    }

    private RzmcConfiguration() {
    }

    static void configure(String[] args) {
        State state = new State(args);
        STATES.values().removeIf(old -> old.uuid.equals(state.uuid));
        STATES.put(state.id, state);
        Thread thread = new Thread(() -> {
            try {
                Rzmc.pluginManager().callEvent(new AsyncPlayerConnectionConfigureEvent(state.connection));
            } catch (Throwable t) {
                Rzmc.logServer(4, "Could not pass event AsyncPlayerConnectionConfigureEvent: " + t);
            } finally {
                Natives.op("config.done", new String[] {state.id});
            }
        }, "rzmc-configure-" + state.id);
        thread.setDaemon(true);
        thread.setContextClassLoader(RzmcConfiguration.class.getClassLoader());
        thread.start();
    }

    static void close(String[] args) {
        State state = STATES.remove(args[0]);
        if (state != null) {
            state.connected = false;
        }
        Rzmc.pluginManager().callEvent(new PlayerConnectionCloseEvent(
                UUID.fromString(args[1]), args[2], new InetSocketAddress(args[3], 0), false));
    }

    static PlayerConfigurationConnection connection(String id) {
        State state = STATES.get(id);
        return state == null ? null : state.connection;
    }
}
