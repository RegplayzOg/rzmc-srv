package dev.rzmc.bridge;

public final class Ev {
    private Ev() {
    }

    public static final int PLAYER_JOIN = 0;
    public static final int PLAYER_QUIT = 1;
    public static final int ASYNC_CHAT = 2;
    public static final int COMMAND_PREPROCESS = 3;
    public static final int BLOCK_BREAK = 4;
    public static final int BLOCK_PLACE = 5;
    public static final int PLAYER_INTERACT = 6;
    public static final int PLAYER_MOVE = 7;
    public static final int ENTITY_DAMAGE = 8;
    public static final int PLAYER_DEATH = 9;
    public static final int INVENTORY_CLICK = 10;
    public static final int INVENTORY_OPEN = 11;
    public static final int INVENTORY_CLOSE = 12;
    public static final int PLAYER_TELEPORT = 13;
    public static final int SERVER_LIST_PING = 14;
    public static final int PLAYER_LOGIN = 15;
    public static final int ASYNC_PRE_LOGIN = 16;
    public static final int SERVER_LOAD = 17;
    public static final int WORLD_LOAD = 18;
    public static final int ENTITY_SPAWN = 19;
    public static final int CREATURE_SPAWN = 20;
    public static final int PLUGIN_MESSAGE = 21;
    public static final int COUNT = 22;

    public static final String[] NAMES = {
        "PlayerJoin", "PlayerQuit", "AsyncChat", "CommandPreprocess", "BlockBreak", "BlockPlace", "PlayerInteract",
        "PlayerMove", "EntityDamage", "PlayerDeath", "InventoryClick", "InventoryOpen", "InventoryClose",
        "PlayerTeleport", "ServerListPing", "PlayerLogin", "AsyncPreLogin", "ServerLoad", "WorldLoad", "EntitySpawn",
        "CreatureSpawn", "PluginMessage"
    };

    public static final Class<?>[] CLASSES = {
        org.bukkit.event.player.PlayerJoinEvent.class,
        org.bukkit.event.player.PlayerQuitEvent.class,
        org.bukkit.event.player.AsyncPlayerChatEvent.class,
        org.bukkit.event.player.PlayerCommandPreprocessEvent.class,
        org.bukkit.event.block.BlockBreakEvent.class,
        org.bukkit.event.block.BlockPlaceEvent.class,
        org.bukkit.event.player.PlayerInteractEvent.class,
        org.bukkit.event.player.PlayerMoveEvent.class,
        org.bukkit.event.entity.EntityDamageEvent.class,
        org.bukkit.event.entity.PlayerDeathEvent.class,
        org.bukkit.event.inventory.InventoryClickEvent.class,
        org.bukkit.event.inventory.InventoryOpenEvent.class,
        org.bukkit.event.inventory.InventoryCloseEvent.class,
        org.bukkit.event.player.PlayerTeleportEvent.class,
        org.bukkit.event.server.ServerListPingEvent.class,
        org.bukkit.event.player.PlayerLoginEvent.class,
        org.bukkit.event.player.AsyncPlayerPreLoginEvent.class,
        org.bukkit.event.server.ServerLoadEvent.class,
        org.bukkit.event.world.WorldLoadEvent.class,
        org.bukkit.event.entity.EntitySpawnEvent.class,
        org.bukkit.event.entity.CreatureSpawnEvent.class,
        org.bukkit.event.player.PlayerRegisterChannelEvent.class,
    };

    public static final Class<?>[] EXTRA = {
        null, null, io.papermc.paper.event.player.AsyncChatEvent.class, null, null, null, null, null,
        org.bukkit.event.entity.EntityDamageByEntityEvent.class, null, null, null, null,
        org.bukkit.event.player.PlayerTeleportEvent.class, com.destroystokyo.paper.event.server.PaperServerListPingEvent.class, null, null, null, null, null, null, null
    };

    public static final int CANCELLED = 1;
    public static final int HAS_STRING = 2;
    public static final int HAS_DOUBLES = 4;
    public static final int FLAG_A = 8;
    public static final int FLAG_B = 16;
}
