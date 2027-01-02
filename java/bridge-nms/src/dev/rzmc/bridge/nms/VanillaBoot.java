package dev.rzmc.bridge.nms;

import com.mojang.authlib.GameProfile;
import dev.rzmc.bridge.Rzmc;
import dev.rzmc.bridge.net.RzmcNet;
import io.netty.channel.ChannelFuture;
import java.lang.reflect.Field;
import java.net.Proxy;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Queue;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.stream.Stream;
import net.minecraft.SharedConstants;
import net.minecraft.core.HolderLookup;
import net.minecraft.core.LayeredRegistryAccess;
import net.minecraft.core.Registry;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.component.DataComponentInitializers;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.Connection;
import net.minecraft.network.PacketProcessor;
import net.minecraft.network.syncher.SynchedEntityData;
import net.minecraft.resources.RegistryDataLoader;
import net.minecraft.server.Bootstrap;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.RegistryLayer;
import net.minecraft.server.ReloadableServerRegistries;
import net.minecraft.server.dedicated.DedicatedPlayerList;
import net.minecraft.server.dedicated.DedicatedServer;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.ServerCommonPacketListenerImpl;
import net.minecraft.server.network.ServerGamePacketListenerImpl;
import net.minecraft.server.network.ServerConnectionListener;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.repository.PackRepository;
import net.minecraft.server.packs.repository.ServerPacksSource;
import net.minecraft.server.packs.resources.CloseableResourceManager;
import net.minecraft.server.packs.resources.MultiPackResourceManager;
import net.minecraft.server.players.PlayerList;
import net.minecraft.tags.TagLoader;
import net.minecraft.util.RandomSource;
import net.minecraft.util.thread.BlockableEventLoop;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.player.Player;
import org.bukkit.craftbukkit.CraftServer;
import sun.misc.Unsafe;

public final class VanillaBoot {
    private static volatile DedicatedServer server;
    private static final Queue<Runnable> TASKS = new ConcurrentLinkedQueue<>();
    private static long serverThreadOffset;

    private VanillaBoot() {
    }

    public static DedicatedServer server() {
        return server;
    }

    public static synchronized void boot(CraftServer craftServer) throws Exception {
        if (server != null) {
            attach(craftServer);
            return;
        }
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        PackRepository packs = ServerPacksSource.createVanillaTrustedRepository();
        packs.reload();
        packs.setSelected(List.of("vanilla"));
        LayeredRegistryAccess<RegistryLayer> registries = loadRegistries(packs);
        serverThreadOffset = unsafe().objectFieldOffset(MinecraftServer.class.getDeclaredField("serverThread"));
        server = hollow(packs, registries);
        attach(craftServer);
        Rzmc.setNmsTick(VanillaBoot::tick);
    }

    private static void attach(CraftServer craftServer) throws ReflectiveOperationException {
        set(MinecraftServer.class, server, "server", craftServer);
        craftServer.console = server;
    }

    private static void tick() {
        DedicatedServer current = server;
        try {
            unsafe().putObject(current, serverThreadOffset, Thread.currentThread());
            for (int i = TASKS.size(); i > 0; i--) {
                runTask(TASKS.poll());
            }
            current.packetProcessor().processQueuedPackets();
        } catch (Throwable t) {
            Rzmc.logServer(4, "Server task processing failed: " + t);
        }
    }

    private static void runTask(Runnable task) {
        try {
            task.run();
        } catch (Throwable t) {
            Rzmc.logServer(4, "Error while running a server task: " + t);
        }
    }

    private static LayeredRegistryAccess<RegistryLayer> loadRegistries(PackRepository packs) {
        LayeredRegistryAccess<RegistryLayer> layers = RegistryLayer.createRegistryAccess();
        try (CloseableResourceManager resources = new MultiPackResourceManager(PackType.SERVER_DATA, packs.openAllSelected())) {
            List<Registry.PendingTags<?>> staticTags = TagLoader.loadTagsForExistingRegistries(resources, layers.getLayer(RegistryLayer.STATIC));
            List<HolderLookup.RegistryLookup<?>> base = TagLoader.buildUpdatedLookups(layers.getAccessForLoading(RegistryLayer.WORLD), staticTags);
            RegistryAccess.Frozen world = RegistryDataLoader.load(resources, base, RegistryDataLoader.WORLD_REGISTRIES, Runnable::run).join();
            List<HolderLookup.RegistryLookup<?>> withWorld = Stream.concat(base.stream(), world.listRegistries()).toList();
            RegistryAccess.Frozen dimensions = RegistryDataLoader.load(resources, withWorld, RegistryDataLoader.DIMENSION_REGISTRIES, Runnable::run).join();
            layers = layers.replaceFrom(RegistryLayer.WORLD, world, dimensions);
            ReloadableServerRegistries.LoadResult loaded = ReloadableServerRegistries.reload(layers, staticTags, resources, Runnable::run).join();
            List<DataComponentInitializers.PendingComponents<?>> components = BuiltInRegistries.DATA_COMPONENT_INITIALIZERS.build(loaded.lookupWithUpdatedTags());
            components.forEach(DataComponentInitializers.PendingComponents::apply);
            staticTags.forEach(Registry.PendingTags::apply);
            return loaded.layers();
        }
    }

    private static DedicatedServer hollow(PackRepository packs, LayeredRegistryAccess<RegistryLayer> registries) throws Exception {
        Unsafe unsafe = unsafe();
        DedicatedServer hollow = (DedicatedServer) unsafe.allocateInstance(DedicatedServer.class);
        set(MinecraftServer.class, hollow, "registries", registries);
        set(BlockableEventLoop.class, hollow, "name", "Server");
        set(BlockableEventLoop.class, hollow, "pendingRunnables", TASKS);
        set(MinecraftServer.class, hollow, "packetProcessor", new PacketProcessor(Thread.currentThread()));
        set(MinecraftServer.class, hollow, "packRepository", packs);
        set(MinecraftServer.class, hollow, "serverThread", Thread.currentThread());
        set(MinecraftServer.class, hollow, "levels", new LinkedHashMap<>());
        set(MinecraftServer.class, hollow, "tickables", new ArrayList<>());
        set(MinecraftServer.class, hollow, "proxy", Proxy.NO_PROXY);
        set(MinecraftServer.class, hollow, "random", RandomSource.create());

        ServerConnectionListener listener = (ServerConnectionListener) unsafe.allocateInstance(ServerConnectionListener.class);
        set(ServerConnectionListener.class, listener, "server", hollow);
        List<ChannelFuture> channels = Collections.synchronizedList(new ArrayList<>());
        List<Connection> connections = Collections.synchronizedList(new ArrayList<>());
        set(ServerConnectionListener.class, listener, "channels", channels);
        set(ServerConnectionListener.class, listener, "connections", connections);
        set(ServerConnectionListener.class, listener, "pendingConnections", new ArrayDeque<>());
        listener.running = true;
        channels.add(RzmcNet.boot(connections));
        set(MinecraftServer.class, hollow, "connection", listener);

        PlayerList players = (PlayerList) unsafe.allocateInstance(DedicatedPlayerList.class);
        set(PlayerList.class, players, "server", hollow);
        set(PlayerList.class, players, "players", new ArrayList<>());
        set(PlayerList.class, players, "playersByUUID", new HashMap<>());
        set(PlayerList.class, players, "registries", registries);
        set(MinecraftServer.class, hollow, "playerList", players);
        return hollow;
    }

    public static ServerPlayer player(Connection connection, GameProfile profile, int id) throws ReflectiveOperationException {
        Unsafe unsafe = unsafe();
        ServerPlayer player = (ServerPlayer) unsafe.allocateInstance(ServerPlayer.class);
        ServerGamePacketListenerImpl listener = (ServerGamePacketListenerImpl) unsafe.allocateInstance(ServerGamePacketListenerImpl.class);
        unsafe.putInt(player, unsafe.objectFieldOffset(Entity.class.getDeclaredField("id")), id);
        set(Entity.class, player, "uuid", profile.id());
        set(Entity.class, player, "stringUUID", profile.id().toString());
        set(Player.class, player, "gameProfile", profile);
        set(Entity.class, player, "entityData", unsafe.allocateInstance(SynchedEntityData.class));
        set(ServerCommonPacketListenerImpl.class, listener, "server", server);
        set(ServerCommonPacketListenerImpl.class, listener, "connection", connection);
        listener.player = player;
        player.connection = listener;
        set(ServerPlayer.class, player, "containerSynchronizer", synchronizer(player));
        player.rzmcMirror = true;
        set(Connection.class, connection, "packetListener", listener);
        return player;
    }

    private static Object synchronizer(ServerPlayer player) throws ReflectiveOperationException {
        Unsafe unsafe = unsafe();
        Class<?> owner = Class.forName("net.minecraft.server.level.ServerPlayer$1");
        Class<?> loaderClass = Class.forName("net.minecraft.server.level.ServerPlayer$1$1");
        Object synchronizer = unsafe.allocateInstance(owner);
        Object loader = unsafe.allocateInstance(loaderClass);
        set(owner, synchronizer, "this$0", player);
        set(loaderClass, loader, "this$1", synchronizer);
        set(loaderClass, loader, "registryHashOps", server.registryAccess().createSerializationContext(net.minecraft.util.HashOps.CRC32C_INSTANCE));
        set(owner, synchronizer, "cache", com.google.common.cache.CacheBuilder.newBuilder().maximumSize(256)
                .build((com.google.common.cache.CacheLoader<Object, Object>) loader));
        return synchronizer;
    }

    private static Unsafe unsafe() {
        try {
            Field field = Unsafe.class.getDeclaredField("theUnsafe");
            field.setAccessible(true);
            return (Unsafe) field.get(null);
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    public static void set(Class<?> owner, Object target, String name, Object value) throws ReflectiveOperationException {
        Unsafe unsafe = unsafe();
        unsafe.putObject(target, unsafe.objectFieldOffset(owner.getDeclaredField(name)), value);
    }
}
