package org.bukkit.craftbukkit;

import dev.rzmc.bridge.*;

import dev.rzmc.bridge.gen.GenServer;
import io.papermc.paper.threadedregions.scheduler.AsyncScheduler;
import io.papermc.paper.threadedregions.scheduler.GlobalRegionScheduler;
import io.papermc.paper.threadedregions.scheduler.RegionScheduler;
import java.io.File;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.UUID;
import java.util.function.Consumer;
import java.util.logging.Level;
import java.util.logging.Logger;
import net.kyori.adventure.audience.Audience;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.serializer.gson.GsonComponentSerializer;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.UnsafeValues;
import org.bukkit.World;
import org.bukkit.block.data.BlockData;
import org.bukkit.command.CommandException;
import org.bukkit.command.CommandMap;
import org.bukkit.command.CommandSender;
import org.bukkit.command.ConsoleCommandSender;
import org.bukkit.command.PluginCommand;
import org.bukkit.command.SimpleCommandMap;
import org.bukkit.entity.Player;
import org.bukkit.plugin.Plugin;
import org.bukkit.plugin.PluginManager;
import org.bukkit.plugin.ServicesManager;
import org.bukkit.plugin.SimplePluginManager;
import org.bukkit.plugin.SimpleServicesManager;
import org.bukkit.plugin.messaging.Messenger;
import org.bukkit.plugin.messaging.StandardMessenger;
import org.bukkit.scheduler.BukkitScheduler;

public final class CraftServer extends CraftServerBase {

    @Override
    public org.bukkit.generator.ChunkGenerator.ChunkData createChunkData(org.bukkit.World world) {
        return dev.rzmc.bridge.PluginGenerators.createData(world);
    }

    @Override
    protected String rzmcOwner() {
        return "server";
    }
    private final File root;
    private final String minecraftVersion;
    private final String serverVersion;
    private final Logger logger = new ServerLogger("Minecraft");
    private final SimpleServicesManager services = new SimpleServicesManager();
    private final StandardMessenger messenger = new StandardMessenger();
    private RzmcPluginManager pluginManager;
    private SimplePluginManager publicPluginManager;
    private RzmcScheduler scheduler;
    private RzmcCommandMap commandMap;
    private final RzmcConsole consoleSender = new RzmcConsole();
    private final RzmcUnsafe unsafe = new RzmcUnsafe();
    private volatile Thread primary;
    private volatile boolean stopping;

    public CraftServer(File root, String minecraftVersion, String serverVersion) {
        this.root = root;
        this.minecraftVersion = minecraftVersion;
        this.serverVersion = serverVersion;
        this.primary = Thread.currentThread();
    }

    public void init(RzmcPluginManager pm, RzmcScheduler sch) {
        this.pluginManager = pm;
        this.scheduler = sch;
        this.commandMap = new RzmcCommandMap(this);
        this.publicPluginManager = new SimplePluginManager(this, commandMap);
        this.publicPluginManager.paperPluginManager = pm;
        for (boolean b : new boolean[] {true, false}) {
            publicPluginManager.defaultPerms.computeIfAbsent(b, k -> new java.util.LinkedHashSet<>());
            publicPluginManager.defSubs.computeIfAbsent(b, k -> new java.util.WeakHashMap<>());
        }
    }

    public RzmcCommandMap commandMap() {
        return commandMap;
    }

    public RzmcConsole console() {
        return consoleSender;
    }

    public void setPrimaryThread(Thread t) {
        this.primary = t;
    }

    @Override
    public String getName() {
        return Natives.serverString(0);
    }

    @Override
    public String getVersion() {
        return "git-Rzmc-" + serverVersion.replaceFirst("^\\S+ ", "").replaceFirst("[+ ].*$", "") + " (MC: " + minecraftVersion + ")";
    }

    @Override
    public String getBukkitVersion() {
        return minecraftVersion + "-R0.1-SNAPSHOT";
    }

    @Override
    public String getMinecraftVersion() {
        return minecraftVersion;
    }

    @Override
    public Collection<? extends Player> getOnlinePlayers() {
        long[] ids = Natives.playerUuids();
        List<Player> out = new ArrayList<>(ids.length / 2);
        for (int i = 0; i + 1 < ids.length; i += 2) {
            out.add(Rzmc.player(new UUID(ids[i], ids[i + 1])));
        }
        return out;
    }

    @Override
    public int getMaxPlayers() {
        return Natives.serverInt(0);
    }

    @Override
    public int getPort() {
        return Natives.serverInt(1);
    }

    @Override
    public int getViewDistance() {
        return Natives.serverInt(2);
    }

    @Override
    public int getSimulationDistance() {
        return Natives.serverInt(3);
    }

    @Override
    public String getIp() {
        return Natives.serverString(4);
    }

    @Override
    public String getMotd() {
        String r = Natives.op("server.call", new String[] {"getMotd"});
        return r != null && r.startsWith("s") ? r.substring(1) : Natives.serverString(3);
    }

    @Override
    public boolean getOnlineMode() {
        return Natives.serverInt(5) != 0;
    }

    @Override
    public int getCurrentTick() {
        return (int) Rzmc.tickCount();
    }

    @Override
    public Player getPlayer(String name) {
        Player best = null;
        int delta = Integer.MAX_VALUE;
        String lower = name.toLowerCase(Locale.ROOT);
        for (Player p : getOnlinePlayers()) {
            if (p.getName().toLowerCase(Locale.ROOT).startsWith(lower)) {
                int d = p.getName().length() - name.length();
                if (d < delta) {
                    best = p;
                    delta = d;
                }
                if (d == 0) {
                    break;
                }
            }
        }
        return best;
    }

    @Override
    public Player getPlayerExact(String name) {
        for (Player p : getOnlinePlayers()) {
            if (p.getName().equalsIgnoreCase(name)) {
                return p;
            }
        }
        return null;
    }

    @Override
    public Player getPlayer(UUID id) {
        for (Player p : getOnlinePlayers()) {
            if (p.getUniqueId().equals(id)) {
                return p;
            }
        }
        return null;
    }

    @Override
    public List<Player> matchPlayer(String partial) {
        List<Player> out = new ArrayList<>();
        String lower = partial.toLowerCase(Locale.ROOT);
        for (Player p : getOnlinePlayers()) {
            if (p.getName().equalsIgnoreCase(partial)) {
                return List.of(p);
            }
            if (p.getName().toLowerCase(Locale.ROOT).contains(lower)) {
                out.add(p);
            }
        }
        return out;
    }

    @Override
    public List<World> getWorlds() {
        String[] names = Natives.worldNames();
        List<World> out = new ArrayList<>(names.length);
        for (String n : names) {
            out.add(Rzmc.world(n));
        }
        return out;
    }

    @Override
    public World getWorld(String name) {
        for (String n : Natives.worldNames()) {
            if (n.equalsIgnoreCase(name)) {
                return Rzmc.world(n);
            }
        }
        return null;
    }

    @Override
    public World getWorld(NamespacedKey key) {
        return getWorld(key.getKey());
    }

    @Override
    public World getWorld(UUID id) {
        for (World w : getWorlds()) {
            if (w.getUID().equals(id)) {
                return w;
            }
        }
        return null;
    }

    @Override
    public PluginManager getPluginManager() {
        return publicPluginManager;
    }

    @Override
    public BukkitScheduler getScheduler() {
        return scheduler;
    }

    @Override
    public GlobalRegionScheduler getGlobalRegionScheduler() {
        return scheduler.global();
    }

    @Override
    public AsyncScheduler getAsyncScheduler() {
        return scheduler.async();
    }

    @Override
    public RegionScheduler getRegionScheduler() {
        return scheduler.region();
    }

    @Override
    public ServicesManager getServicesManager() {
        return services;
    }

    @Override
    public Messenger getMessenger() {
        return messenger;
    }

    @Override
    public Logger getLogger() {
        return logger;
    }

    @Override
    public CommandMap getCommandMap() {
        return commandMap;
    }

    @Override
    public PluginCommand getPluginCommand(String name) {
        org.bukkit.command.Command c = commandMap.getCommand(name);
        return c instanceof PluginCommand pc ? pc : null;
    }

    @Override
    public boolean dispatchCommand(CommandSender sender, String line) throws CommandException {
        if (line.startsWith("/")) {
            line = line.substring(1);
        }
        return commandMap.dispatch(sender, line);
    }

    @Override
    public ConsoleCommandSender getConsoleSender() {
        return consoleSender;
    }

    @Override
    public File getWorldContainer() {
        return new File(Natives.serverString(5));
    }

    @Override
    public File getPluginsFolder() {
        return Rzmc.pluginsFolder();
    }

    @Override
    public File getUpdateFolderFile() {
        return new File(getPluginsFolder(), "update");
    }

    @Override
    public String getUpdateFolder() {
        return "update";
    }

    @Override
    public boolean isPrimaryThread() {
        return Thread.currentThread() == primary;
    }

    @Override
    public boolean isOwnedByCurrentRegion(org.bukkit.World world, io.papermc.paper.math.Position position) {
        return isPrimaryThread();
    }

    @Override
    public boolean isOwnedByCurrentRegion(org.bukkit.World world, io.papermc.paper.math.Position position, int squareRadiusChunks) {
        return isPrimaryThread();
    }

    @Override
    public boolean isOwnedByCurrentRegion(org.bukkit.Location location) {
        return isPrimaryThread();
    }

    @Override
    public boolean isOwnedByCurrentRegion(org.bukkit.Location location, int squareRadiusChunks) {
        return isPrimaryThread();
    }

    @Override
    public boolean isOwnedByCurrentRegion(org.bukkit.World world, int chunkX, int chunkZ) {
        return isPrimaryThread();
    }

    @Override
    public boolean isOwnedByCurrentRegion(org.bukkit.World world, int chunkX, int chunkZ, int squareRadiusChunks) {
        return isPrimaryThread();
    }

    @Override
    public boolean isOwnedByCurrentRegion(org.bukkit.World world, int minChunkX, int minChunkZ, int maxChunkX, int maxChunkZ) {
        return isPrimaryThread();
    }

    @Override
    public boolean isOwnedByCurrentRegion(org.bukkit.entity.Entity entity) {
        return isPrimaryThread();
    }

    @Override
    public boolean isGlobalTickThread() {
        return isPrimaryThread();
    }

    @Override
    public boolean isStopping() {
        return stopping;
    }

    public void markStopping() {
        stopping = true;
    }

    private final RzmcItemFactory itemFactory = new RzmcItemFactory();

    @Override
    public org.bukkit.inventory.ItemFactory getItemFactory() {
        return itemFactory;
    }

    @Override
    public UnsafeValues getUnsafe() {
        return unsafe;
    }

    @Override
    public Iterable<? extends Audience> audiences() {
        List<Audience> out = new ArrayList<>(getOnlinePlayers());
        out.add(consoleSender);
        return out;
    }

    @Override
    public int broadcastMessage(String message) {
        return broadcast(message, "bukkit.broadcast.user");
    }

    @Override
    public int broadcast(String message, String permission) {
        Natives.broadcast(GsonComponentSerializer.gson().serialize(Component.text(message)));
        return getOnlinePlayers().size();
    }

    @Override
    public int broadcast(Component message) {
        Natives.broadcast(GsonComponentSerializer.gson().serialize(message));
        return getOnlinePlayers().size();
    }

    @Override
    public BlockData createBlockData(Material material) {
        return BlockDataProxy.create(material);
    }

    @Override
    public BlockData createBlockData(Material material, Consumer<? super BlockData> consumer) {
        BlockData d = BlockDataProxy.create(material);
        if (consumer != null) {
            consumer.accept(d);
        }
        return d;
    }

    @Override
    public BlockData createBlockData(String data) throws IllegalArgumentException {
        return BlockDataProxy.parse(data);
    }

    @Override
    public BlockData createBlockData(Material material, String data) throws IllegalArgumentException {
        return data == null ? BlockDataProxy.create(material) : BlockDataProxy.parse(material.getKey() + data);
    }

    @Override
    public com.destroystokyo.paper.profile.PlayerProfile createProfile(UUID id, String name) {
        return Proxies.profile(id, name);
    }

    @Override
    public com.destroystokyo.paper.profile.PlayerProfile createProfile(UUID id) {
        return new RzmcProfile(id, null);
    }

    @Override
    public com.destroystokyo.paper.profile.PlayerProfile createProfile(String name) {
        return new RzmcProfile(null, name);
    }

    @Override
    public com.destroystokyo.paper.profile.PlayerProfile createProfileExact(UUID id, String name) {
        return new RzmcProfile(id, name);
    }

    @Override
    public org.bukkit.profile.PlayerProfile createPlayerProfile(UUID id) {
        return new RzmcProfile(id, null);
    }

    @Override
    public org.bukkit.profile.PlayerProfile createPlayerProfile(String name) {
        return new RzmcProfile(null, name);
    }

    @Override
    public org.bukkit.profile.PlayerProfile createPlayerProfile(UUID id, String name) {
        return new RzmcProfile(id, name);
    }

    @Override
    public void shutdown() {
        Natives.dispatchVanilla(true, 0, 0, "stop");
    }


    @Override
    public org.bukkit.inventory.Inventory createInventory(org.bukkit.inventory.InventoryHolder holder, int size) {
        return RzmcInventory.create(holder, size, null);
    }

    @Override
    public org.bukkit.inventory.Inventory createInventory(org.bukkit.inventory.InventoryHolder holder, int size, String title) {
        return RzmcInventory.create(holder, size, title == null ? null : net.kyori.adventure.text.serializer.legacy.LegacyComponentSerializer.legacySection().deserialize(title));
    }

    @Override
    public org.bukkit.inventory.Inventory createInventory(org.bukkit.inventory.InventoryHolder holder, int size, Component title) {
        return RzmcInventory.create(holder, size, title);
    }

    @Override
    public org.bukkit.inventory.Inventory createInventory(org.bukkit.inventory.InventoryHolder holder, org.bukkit.event.inventory.InventoryType type) {
        return RzmcInventory.create(holder, type, null);
    }

    @Override
    public org.bukkit.inventory.Inventory createInventory(org.bukkit.inventory.InventoryHolder holder, org.bukkit.event.inventory.InventoryType type, String title) {
        return RzmcInventory.create(holder, type, title == null ? null : net.kyori.adventure.text.serializer.legacy.LegacyComponentSerializer.legacySection().deserialize(title));
    }

    @Override
    public org.bukkit.inventory.Inventory createInventory(org.bukkit.inventory.InventoryHolder holder, org.bukkit.event.inventory.InventoryType type, Component title) {
        return RzmcInventory.create(holder, type, title);
    }

    @Override
    public org.bukkit.boss.BossBar createBossBar(String title, org.bukkit.boss.BarColor color, org.bukkit.boss.BarStyle style, org.bukkit.boss.BarFlag... flags) {
        return Extras.createBar(null, title, color, style, flags);
    }

    @Override
    public org.bukkit.boss.KeyedBossBar createBossBar(NamespacedKey key, String title, org.bukkit.boss.BarColor color, org.bukkit.boss.BarStyle style, org.bukkit.boss.BarFlag... flags) {
        return Extras.createBar(key, title, color, style, flags);
    }

    @Override
    public java.util.Iterator<org.bukkit.boss.KeyedBossBar> getBossBars() {
        return Extras.bars().iterator();
    }

    @Override
    public org.bukkit.boss.KeyedBossBar getBossBar(NamespacedKey key) {
        return Extras.bar(key);
    }

    @Override
    public boolean removeBossBar(NamespacedKey key) {
        return Extras.removeBar(key);
    }

    @Override
    public org.bukkit.scoreboard.ScoreboardManager getScoreboardManager() {
        return Scoreboards.manager();
    }

    @Override
    public org.bukkit.scoreboard.Criteria getScoreboardCriteria(String name) {
        return Scoreboards.criteria(name);
    }

    @Override
    public org.bukkit.help.HelpMap getHelpMap() {
        return Extras.help();
    }

    @Override
    public org.bukkit.OfflinePlayer getOfflinePlayer(String name) {
        return Lists.offline(name);
    }

    @Override
    public org.bukkit.OfflinePlayer getOfflinePlayer(UUID id) {
        return Lists.offline(id, null);
    }

    @Override
    public org.bukkit.OfflinePlayer getOfflinePlayerIfCached(String name) {
        return Lists.cachedOffline(name);
    }

    @Override
    public org.bukkit.OfflinePlayer[] getOfflinePlayers() {
        return Lists.knownPlayers();
    }

    @Override
    public UUID getPlayerUniqueId(String name) {
        Player p = getPlayerExact(name);
        if (p != null) {
            return p.getUniqueId();
        }
        return Lists.cachedUuid(name);
    }

    @Override
    public org.bukkit.BanList<?> getBanList(org.bukkit.BanList.Type type) {
        return Lists.Bans.of(type);
    }

    @Override
    public java.util.Set<org.bukkit.OfflinePlayer> getBannedPlayers() {
        return Lists.listPlayers("banned-players.json");
    }

    @Override
    public java.util.Set<String> getIPBans() {
        java.util.Set<String> out = new java.util.LinkedHashSet<>();
        for (org.bukkit.BanEntry<?> e : Lists.Bans.ip().getBanEntries()) {
            out.add(e.getTarget());
        }
        return out;
    }

    @Override
    public java.util.Set<org.bukkit.OfflinePlayer> getOperators() {
        return Lists.listPlayers("ops.json");
    }

    @Override
    public java.util.Set<org.bukkit.OfflinePlayer> getWhitelistedPlayers() {
        return Lists.listPlayers("whitelist.json");
    }

    @Override
    public void reloadWhitelist() {
        Ops.call("list.reload", "whitelist.json");
    }

    @Override
    public boolean addRecipe(org.bukkit.inventory.Recipe recipe) {
        return RecipeStore.add(recipe);
    }

    @Override
    public boolean addRecipe(org.bukkit.inventory.Recipe recipe, boolean resend) {
        return RecipeStore.add(recipe);
    }

    @Override
    public java.util.Iterator<org.bukkit.inventory.Recipe> recipeIterator() {
        return RecipeStore.iterator();
    }

    @Override
    public org.bukkit.inventory.Recipe getRecipe(NamespacedKey key) {
        return RecipeStore.get(key);
    }

    @Override
    public java.util.List<org.bukkit.inventory.Recipe> getRecipesFor(org.bukkit.inventory.ItemStack result) {
        return RecipeStore.forResult(result);
    }

    @Override
    public boolean removeRecipe(NamespacedKey key) {
        return RecipeStore.remove(key);
    }

    @Override
    public boolean removeRecipe(NamespacedKey key, boolean resend) {
        return RecipeStore.remove(key);
    }

    @Override
    public boolean hasRecipe(NamespacedKey key) {
        return RecipeStore.has(key);
    }

    @Override
    public void clearRecipes() {
        RecipeStore.clear();
    }

    @Override
    public void resetRecipes() {
        RecipeStore.reset();
    }

    @Override
    public void updateRecipes() {
        Ops.call("recipe.update");
    }

    @Override
    public World createWorld(org.bukkit.WorldCreator creator) {
        return Worlds.create(creator);
    }

    @Override
    public boolean unloadWorld(String name, boolean save) {
        return Worlds.unload(name, save);
    }

    @Override
    public boolean unloadWorld(World world, boolean save) {
        return Worlds.unload(world.getName(), save);
    }

    @Override
    public void sendPluginMessage(Plugin source, String channel, byte[] message) {
        StandardMessenger.validatePluginMessage(getMessenger(), source, channel, message);
        for (Player p : getOnlinePlayers()) {
            p.sendPluginMessage(source, channel, message);
        }
    }

    @Override
    public java.util.Set<String> getListeningPluginChannels() {
        return new java.util.HashSet<>(messenger.getIncomingChannels());
    }

    private static final class ServerLogger extends Logger {
        ServerLogger(String name) {
            super(name, null);
            setUseParentHandlers(false);
            addHandler(new NativeHandler(false));
            setLevel(Level.ALL);
        }
    }

    @Override
    public <T extends org.bukkit.Keyed> org.bukkit.Tag<T> getTag(String registry, NamespacedKey tag, Class<T> clazz) {
        return Tags.get(registry, tag, clazz);
    }

    @Override
    public <T extends org.bukkit.Keyed> Iterable<org.bukkit.Tag<T>> getTags(String registry, Class<T> clazz) {
        return Tags.all(registry, clazz);
    }

    @Override
    public java.nio.file.Path getLevelDirectory() {
        return root.toPath().resolve(Natives.serverString(6));
    }

    @Override
    public boolean addRecipes(Iterable<org.bukkit.inventory.Recipe> recipes) {
        boolean all = true;
        for (org.bukkit.inventory.Recipe r : recipes) {
            all &= addRecipe(r);
        }
        return all;
    }

    @Override
    public boolean removeRecipes(Iterable<NamespacedKey> keys) {
        boolean any = false;
        for (NamespacedKey k : keys) {
            any |= removeRecipe(k);
        }
        return any;
    }

    @Override
    public org.bukkit.ServerTickManager getServerTickManager() {
        return Server35.tickManager();
    }

    @Override
    public org.bukkit.ServerLinks getServerLinks() {
        return Server35.serverLinks();
    }

    @Override
    public org.bukkit.inventory.Merchant createMerchant(Component title) {
        return Server35.merchant();
    }

    @Override
    public org.bukkit.inventory.Merchant createMerchant(String title) {
        return Server35.merchant();
    }

    @Override
    public org.bukkit.inventory.Merchant createMerchant() {
        return Server35.merchant();
    }

    @Override
    public org.bukkit.util.CachedServerIcon getServerIcon() {
        return Server35.serverIcon(root);
    }

    @Override
    public org.bukkit.util.CachedServerIcon loadServerIcon(java.awt.image.BufferedImage image) throws Exception {
        return Server35.loadIcon(image);
    }

    @Override
    public org.bukkit.util.CachedServerIcon loadServerIcon(File file) throws Exception {
        return Server35.loadIcon(file);
    }

    @Override
    public java.util.Map<String, String[]> getCommandAliases() {
        return Server35.commandAliases(root);
    }

    @Override
    public CommandSender createCommandSender(Consumer<? super Component> feedback) {
        return Server35.sender(feedback);
    }

    @Override
    public org.bukkit.WorldBorder createWorldBorder() {
        return Server35.detachedBorder();
    }

    @Override
    public void motd(Component motd) {
        setMotd(net.kyori.adventure.text.serializer.legacy.LegacyComponentSerializer.legacySection().serialize(motd));
    }

    @Override
    public Component motd() {
        return net.kyori.adventure.text.serializer.legacy.LegacyComponentSerializer.legacySection().deserialize(getMotd());
    }

    @Override
    @SuppressWarnings("unchecked")
    public <B extends org.bukkit.BanList<E>, E> B getBanList(io.papermc.paper.ban.BanListType<B> type) {
        return (B) Lists.Bans.of(type == io.papermc.paper.ban.BanListType.IP ? org.bukkit.BanList.Type.IP : org.bukkit.BanList.Type.PROFILE);
    }

    @Override
    public <T extends org.bukkit.Keyed> org.bukkit.Registry<T> getRegistry(Class<T> type) {
        return Registries.of(type);
    }

    @Override
    public org.bukkit.Server.Spigot spigot() {
        return spigotApi;
    }

    private final org.bukkit.Server.Spigot spigotApi = new SpigotApi();

    public final class SpigotApi extends org.bukkit.Server.Spigot {
        public org.bukkit.configuration.file.YamlConfiguration getConfig() {
            return getSpigotConfig();
        }

        public org.bukkit.configuration.file.YamlConfiguration getSpigotConfig() {
            org.bukkit.configuration.file.YamlConfiguration c = new org.bukkit.configuration.file.YamlConfiguration();
            c.set("settings.bungeecord", false);
            c.set("settings.restart-on-crash", false);
            return c;
        }

        public org.bukkit.configuration.file.YamlConfiguration getBukkitConfig() {
            org.bukkit.configuration.file.YamlConfiguration c = new org.bukkit.configuration.file.YamlConfiguration();
            c.set("settings.allow-end", getAllowEnd());
            c.set("settings.update-folder", "update");
            return c;
        }

        public org.bukkit.configuration.file.YamlConfiguration getPaperConfig() {
            io.papermc.paper.configuration.ServerConfiguration server = getServerConfig();
            org.bukkit.configuration.file.YamlConfiguration c = new org.bukkit.configuration.file.YamlConfiguration();
            c.set("proxies.bungee-cord.online-mode", server.isProxyOnlineMode());
            c.set("proxies.velocity.enabled", false);
            c.set("proxies.velocity.online-mode", server.isProxyOnlineMode());
            c.set("proxies.velocity.secret", "");
            c.set("proxies.proxy-protocol", false);
            return c;
        }
    }

    @Override
    public void allowPausing(Plugin plugin, boolean value) {
        dev.rzmc.bridge.World36.allowPausing(plugin, value);
    }

    @Override
    public org.bukkit.map.MapView createMap(World world) {
        return dev.rzmc.bridge.World36.createMap(world);
    }

    @Override
    @SuppressWarnings("deprecation")
    public org.bukkit.map.MapView getMap(int id) {
        return dev.rzmc.bridge.World36.getMap(id);
    }

    @Override
    public org.bukkit.inventory.Recipe getCraftingRecipe(org.bukkit.inventory.ItemStack[] craftingMatrix, World world) {
        return dev.rzmc.bridge.World36.craftingRecipe(craftingMatrix, world);
    }

    @Override
    public org.bukkit.packs.ResourcePack getServerResourcePack() {
        return dev.rzmc.bridge.World36.serverResourcePack();
    }

    @Override
    public io.papermc.paper.configuration.ServerConfiguration getServerConfig() {
        return dev.rzmc.bridge.World36.serverConfig();
    }

    @Override
    public org.bukkit.potion.PotionBrewer getPotionBrewer() {
        return dev.rzmc.bridge.World36.potionBrewer();
    }

    @Override
    public com.destroystokyo.paper.entity.ai.MobGoals getMobGoals() {
        return dev.rzmc.bridge.World36.mobGoals();
    }

    @Override
    public org.bukkit.entity.EntityFactory getEntityFactory() {
        return dev.rzmc.bridge.World36.entityFactory();
    }

    @Override
    public org.bukkit.structure.StructureManager getStructureManager() {
        return dev.rzmc.bridge.World36.structureManager();
    }

    @Override
    public io.papermc.paper.datapack.DatapackManager getDatapackManager() {
        return dev.rzmc.bridge.World36.datapackManager();
    }
}
