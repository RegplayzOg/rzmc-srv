package dev.rzmc.bridge;

import java.io.File;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.Bukkit;

public final class Rzmc {
    private static org.bukkit.craftbukkit.CraftServer server;
    private static RzmcPluginManager pluginManager;
    private static RzmcScheduler scheduler;
    private static File root;
    private static final Map<String, RzmcWorld> WORLDS = new ConcurrentHashMap<>();
    private static final Map<UUID, RzmcPlayer> PLAYERS = new ConcurrentHashMap<>();
    private static final Map<UUID, org.bukkit.entity.Entity> ENTITIES = new ConcurrentHashMap<>();
    private static long tickCount;
    private static volatile Runnable nmsTick;
    private static final List<RzmcLifecycleManager> LIFECYCLE = new ArrayList<>();

    private Rzmc() {
    }

    static List<RzmcLifecycleManager> lifecycleManagers() {
        return LIFECYCLE;
    }

    static void fireCommandsLifecycle() {
        for (RzmcLifecycleManager m : new ArrayList<>(LIFECYCLE)) {
            if (m.takeCommandsFire()) {
                m.fire("commands", new CommandsEvent(m.plugin().getName()));
            }
        }
    }

    public static org.bukkit.craftbukkit.CraftServer server() {
        return server;
    }

    public static RzmcPluginManager pluginManager() {
        return pluginManager;
    }

    public static RzmcScheduler scheduler() {
        return scheduler;
    }

    public static File root() {
        return root;
    }

    private static final java.util.concurrent.atomic.AtomicInteger CONVERSING = new java.util.concurrent.atomic.AtomicInteger();

    public static int conversing() {
        return CONVERSING.get();
    }

    public static void conversationDelta(int d) {
        CONVERSING.addAndGet(d);
        pluginManager.refreshListening();
    }

    public static int dataVersion() {
        return Natives.serverInt(6);
    }

    public static long tickCount() {
        return tickCount;
    }

    public static void logServer(int level, String message) {
        Natives.log(level, message);
    }

    public static RzmcWorld world(String name) {
        RzmcWorld w = WORLDS.get(name);
        if (w == null) {
            w = WORLDS.computeIfAbsent(name, RzmcWorld::new);
        }
        return w;
    }

    public static void forgetWorld(String name) {
        WORLDS.remove(name);
    }

    public static RzmcPlayer playerIfOnline(UUID id) {
        long[] ids = Natives.playerUuids();
        for (int i = 0; i + 1 < ids.length; i += 2) {
            if (ids[i] == id.getMostSignificantBits() && ids[i + 1] == id.getLeastSignificantBits()) {
                return player(id);
            }
        }
        return null;
    }

    public static RzmcPlayer player(UUID id) {
        RzmcPlayer p = PLAYERS.get(id);
        if (p == null) {
            p = PLAYERS.computeIfAbsent(id, RzmcPlayer::new);
        }
        return p;
    }

    public static void forget(UUID id) {
        PLAYERS.remove(id);
        ENTITIES.remove(id);
    }

    public static org.bukkit.entity.Entity entity(UUID id) {
        return ENTITIES.computeIfAbsent(id, Ents::of);
    }

    public static org.bukkit.entity.LivingEntity livingEntity(UUID id) {
        RzmcPlayer p = PLAYERS.get(id);
        if (p != null) {
            return p;
        }
        if (EntityOps.type(id) == org.bukkit.entity.EntityType.PLAYER) {
            return player(id);
        }
        org.bukkit.entity.Entity e = entity(id);
        return e instanceof org.bukkit.entity.LivingEntity l ? l : new RzmcLivingEntity(id);
    }

    public static org.bukkit.entity.Entity anyEntity(UUID id) {
        RzmcPlayer p = PLAYERS.get(id);
        if (p != null) {
            return p;
        }
        if (EntityOps.type(id) == org.bukkit.entity.EntityType.PLAYER) {
            return player(id);
        }
        return entity(id);
    }

    public static org.bukkit.inventory.InventoryView inventoryView(org.bukkit.entity.Player p) {
        return InventoryViews.of(p);
    }

    public static File pluginsFolder() {
        File absolute = new File(root, "plugins");
        try {
            if (root.getCanonicalFile().equals(new File("").getCanonicalFile())) {
                return new File("plugins");
            }
        } catch (java.io.IOException e) {
            return absolute;
        }
        return absolute;
    }

    public static void boot(String serverDir, String minecraftVersion, String serverVersion) throws Exception {
        root = new File(serverDir);
        dev.rzmc.bridge.log.RzmcLog4j.install();
        server = new org.bukkit.craftbukkit.CraftServer(root, minecraftVersion, serverVersion);
        pluginManager = new RzmcPluginManager(server);
        scheduler = new RzmcScheduler();
        java.util.logging.LogManager.getLogManager().reset();
        java.util.logging.Logger.getLogger("").addHandler(new NativeHandler(false));
        Bukkit.setServer(server);
        if (Boolean.getBoolean("rzmc.nms")) {
            Class.forName("dev.rzmc.bridge.nms.VanillaBoot").getMethod("boot", org.bukkit.craftbukkit.CraftServer.class).invoke(null, server);
        }
        server.init(pluginManager, scheduler);
        server.setPrimaryThread(Thread.currentThread());
        Commands.installBuiltins(server.commandMap());
        server.commandMap().enableMirror();
    }

    public static int load(int unused) {
        return pluginManager.loadFromFolder(new File(root, "plugins"));
    }

    public static void enable(int stage) {
        pluginManager.enableStage(stage);
        fireCommandsLifecycle();
    }

    public static void tick(long count) {
        server.setPrimaryThread(Thread.currentThread());
        tickCount = count;
        for (RzmcPlayer p : PLAYERS.values()) {
            p.getLocation();
            if (count % 20 == 0) {
                p.getAddress();
            }
        }
        scheduler.tick(count);
        Ops36.tick(count);
        Runnable hook = nmsTick;
        if (hook != null) {
            hook.run();
        }
    }

    public static void setNmsTick(Runnable hook) {
        nmsTick = hook;
    }

    public static boolean executeCommand(boolean console, long hi, long lo, String label, String[] args) {
        return Commands.execute(console, hi, lo, label, args);
    }

    public static String executeBlockCommand(String world, int x, int y, int z, String name, String label, String[] args) {
        return Commands.executeBlock(world, x, y, z, name, label, args);
    }

    public static String[] tabComplete(boolean console, long hi, long lo, String label, String[] args) {
        return Commands.tab(console, hi, lo, label, args);
    }

    public static byte[] generateChunk(String world, int cx, int cz) {
        return PluginGenerators.generate(world, cx, cz);
    }

    public static boolean hasGenerator(String world) {
        return PluginGenerators.has(world);
    }

    public static int pluginCount() {
        return pluginManager.getPlugins().length;
    }

    public static String describePlugins() {
        return pluginManager.describe();
    }

    public static boolean hostHasPermission(long hi, long lo, String permission) {
        RzmcPlayer p = PLAYERS.get(new UUID(hi, lo));
        return p != null && p.hasPermission(permission);
    }

    public static String eventNames() {
        return String.join(",", Ev.NAMES);
    }

    public static void shutdown() {
        server.markStopping();
        try {
            pluginManager.disablePlugins();
        } catch (Throwable t) {
            logServer(4, "Error while disabling plugins: " + t);
        }
        scheduler.shutdown();
        try {
            java.nio.file.Files.writeString(new File(root, "rzmc-missing.txt").toPath(), Missing.report());
        } catch (java.io.IOException ignored) {
        }
    }
}
