package dev.rzmc.bridge;

import io.papermc.paper.chat.ChatRenderer;
import io.papermc.paper.event.player.AsyncChatEvent;
import java.net.InetAddress;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.UUID;
import net.kyori.adventure.audience.Audience;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.serializer.gson.GsonComponentSerializer;
import net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer;
import org.bukkit.Location;
import org.bukkit.block.Block;
import org.bukkit.block.BlockFace;
import org.bukkit.entity.Player;
import org.bukkit.event.Event;
import org.bukkit.event.block.Action;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.block.BlockPlaceEvent;
import org.bukkit.event.entity.CreatureSpawnEvent;
import org.bukkit.event.entity.EntityDamageByEntityEvent;
import org.bukkit.event.entity.EntityDamageEvent;
import org.bukkit.event.entity.EntitySpawnEvent;
import org.bukkit.event.entity.PlayerDeathEvent;
import org.bukkit.event.inventory.ClickType;
import org.bukkit.event.inventory.InventoryAction;
import org.bukkit.event.inventory.InventoryClickEvent;
import org.bukkit.event.inventory.InventoryCloseEvent;
import org.bukkit.event.inventory.InventoryOpenEvent;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.event.player.AsyncPlayerChatEvent;
import org.bukkit.event.player.AsyncPlayerPreLoginEvent;
import org.bukkit.event.player.PlayerCommandPreprocessEvent;
import org.bukkit.event.player.PlayerInteractEvent;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerLoginEvent;
import org.bukkit.event.player.PlayerMoveEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.event.player.PlayerTeleportEvent;
import org.bukkit.event.server.ServerListPingEvent;
import org.bukkit.event.server.ServerLoadEvent;
import org.bukkit.event.world.WorldLoadEvent;
import org.bukkit.inventory.ItemStack;

public final class EventBridge {
    private static final GsonComponentSerializer GSON = GsonComponentSerializer.gson();
    private static final PlainTextComponentSerializer PLAIN = PlainTextComponentSerializer.plainText();
    static final BlockFace[] FACES = {BlockFace.DOWN, BlockFace.UP, BlockFace.NORTH, BlockFace.SOUTH, BlockFace.WEST, BlockFace.EAST};

    private static final ThreadLocal<String> RS = ThreadLocal.withInitial(() -> "");
    private static final ThreadLocal<double[]> RD = ThreadLocal.withInitial(() -> new double[0]);

    private EventBridge() {
    }

    public static String resultString() {
        return RS.get();
    }

    public static double[] resultDoubles() {
        return RD.get();
    }

    static ItemStack item(String id, int count) {
        if (id == null || id.isEmpty() || id.equals("minecraft:air")) {
            return new ItemStack(org.bukkit.Material.AIR);
        }
        if (id.startsWith("{")) {
            ItemStack parsed = ItemCodec.fromJson(id);
            return parsed == null ? new ItemStack(org.bukkit.Material.AIR) : parsed;
        }
        return new ItemStack(Materials.fromKey(id), Math.max(count, 1));
    }

    static Location loc(String world, double[] d, int o) {
        return new Location(Rzmc.world(world), d[o], d[o + 1], d[o + 2], (float) d[o + 3], (float) d[o + 4]);
    }

    public static int fireNamed(String name, String[] args) {
        try {
            if (name.equals("RzmcConfigure")) {
                RzmcConfiguration.configure(args);
                RS.set("");
                return 0;
            }
            if (name.equals("RzmcConfigureClose")) {
                RzmcConfiguration.close(args);
                RS.set("");
                return 0;
            }
            if (name.equals("PlayerCustomClickEvent")) {
                RzmcDialogs.click(args);
                RS.set("");
                return 0;
            }
            if (name.equals("RzmcChunkLoaded")) {
                RzmcWorld.chunkLoaded(Long.parseLong(args[0]), Boolean.parseBoolean(args[1]));
                RS.set("");
                return 0;
            }
            if (name.equals("RzmcPermissionsChanged")) {
                Rzmc.player(UUID.fromString(args[0])).recalculatePermissions();
                RS.set("");
                return 0;
            }
            String[] out = new String[1];
            int f = GenericEvents.fire(name, args, out);
            RS.set(out[0] == null ? "" : out[0]);
            return f;
        } catch (Throwable t) {
            StringBuilder where = new StringBuilder();
            StackTraceElement[] st = t.getStackTrace();
            for (int k = 0; k < Math.min(st.length, 10); k++) {
                where.append(" < ").append(st[k]);
            }
            for (Throwable c = t.getCause(); c != null; c = c.getCause()) {
                where.append(" | caused by ").append(c);
                StackTraceElement[] cs = c.getStackTrace();
                for (int k = 0; k < Math.min(cs.length, 6); k++) {
                    where.append(" < ").append(cs[k]);
                }
            }
            Rzmc.logServer(4, "Could not pass event " + name + ": " + t + where);
            return 0;
        }
    }

    public static int fire(int kind, long hi, long lo, String a, String b, int[] i, double[] d) {
        try {
            return dispatch(kind, hi, lo, a, b, i, d);
        } catch (Throwable t) {
            Rzmc.logServer(4, "Could not pass event " + Ev.NAMES[kind] + ": " + t);
            return 0;
        }
    }

    private static int dispatch(int kind, long hi, long lo, String a, String b, int[] i, double[] d) throws Exception {
        RS.set("");
        RD.set(new double[0]);
        RzmcPluginManager pm = Rzmc.pluginManager();
        boolean entityKind = kind == Ev.ENTITY_DAMAGE || kind == Ev.ENTITY_SPAWN || kind == Ev.CREATURE_SPAWN;
        RzmcPlayer p = hi == 0 && lo == 0 || entityKind ? null : Rzmc.player(new UUID(hi, lo));
        switch (kind) {
            case Ev.PLAYER_JOIN: {
                try {
                    Lists.remember(p.getUniqueId(), p.getName());
                } catch (RuntimeException ignored) {
                }
                PlayerJoinEvent e = new PlayerJoinEvent(p, a.isEmpty() ? null : GSON.deserialize(a));
                pm.callEvent(e);
                Component m = e.joinMessage();
                RS.set(m == null ? "" : GSON.serialize(m));
                return m == null ? Ev.FLAG_A : Ev.HAS_STRING;
            }
            case Ev.PLAYER_QUIT: {
                PlayerQuitEvent e = new PlayerQuitEvent(p, a.isEmpty() ? null : GSON.deserialize(a), PlayerQuitEvent.QuitReason.DISCONNECTED);
                pm.callEvent(e);
                Component m = e.quitMessage();
                RS.set(m == null ? "" : GSON.serialize(m));
                Rzmc.forget(p.getUniqueId());
                return m == null ? Ev.FLAG_A : Ev.HAS_STRING;
            }
            case Ev.PLUGIN_MESSAGE: {
                byte[] data = java.util.Base64.getDecoder().decode(b);
                if (a.equals("rzmc:join")) {
                    Channels.announce(p);
                    a = "minecraft:register";
                }
                if (a.equals("minecraft:register") || a.equals("REGISTER") || a.equals("minecraft:unregister") || a.equals("UNREGISTER")) {
                    boolean reg = a.endsWith("register") && !a.endsWith("unregister") && !a.equals("UNREGISTER") || a.equals("REGISTER");
                    for (String ch : new String(data, java.nio.charset.StandardCharsets.UTF_8).split("\u0000")) {
                        if (ch.isEmpty()) {
                            continue;
                        }
                        if (reg) {
                            p.addChannel(ch);
                            pm.callEvent(new org.bukkit.event.player.PlayerRegisterChannelEvent(p, ch));
                        } else {
                            p.removeChannel(ch);
                            pm.callEvent(new org.bukkit.event.player.PlayerUnregisterChannelEvent(p, ch));
                        }
                    }
                } else {
                    Rzmc.server().getMessenger().dispatchIncomingMessage(p, a, data);
                }
                return 0;
            }
            case Ev.ASYNC_CHAT: {
                if (p != null && p.isConversing()) {
                    p.acceptConversationInput(a);
                    RS.set(GSON.serialize(Component.text(a)));
                    return Ev.CANCELLED | Ev.HAS_STRING;
                }
                boolean async = i == null || i.length == 0 || i[0] != 0;
                Set<Audience> viewers = new HashSet<>(Rzmc.server().getOnlinePlayers());
                int onlineCount = viewers.size();
                Component original = Component.text(a);
                ChatRenderer defaultRenderer = ChatRenderer.defaultRenderer();
                AsyncChatEvent e = new AsyncChatEvent(async, p, viewers, defaultRenderer, original, original, null);
                boolean legacyListeners = pm.hasListeners(AsyncPlayerChatEvent.class);
                pm.callEvent(e);
                boolean cancelled = e.isCancelled();
                Component msg = e.message();
                boolean custom = e.renderer() != defaultRenderer || !msg.equals(original);
                String format = null;
                String legacyMessage = null;
                Set<Player> legacyRecips = null;
                if (legacyListeners && !cancelled) {
                    Set<Player> recips = new HashSet<>();
                    for (Audience au : e.viewers()) {
                        if (au instanceof Player pl) {
                            recips.add(pl);
                        }
                    }
                    AsyncPlayerChatEvent le = new AsyncPlayerChatEvent(async, p, PLAIN.serialize(msg), recips);
                    le.setFormat("<%1$s> %2$s");
                    pm.callEvent(le);
                    cancelled = le.isCancelled();
                    legacyMessage = le.getMessage();
                    format = le.getFormat();
                    legacyRecips = le.getRecipients();
                    if (!legacyMessage.equals(PLAIN.serialize(msg))) {
                        msg = net.kyori.adventure.text.serializer.legacy.LegacyComponentSerializer.legacySection().deserialize(legacyMessage);
                        custom = true;
                    }
                    if (!"<%1$s> %2$s".equals(format)) {
                        custom = true;
                    }
                    if (legacyRecips.size() != recips.size()) {
                        custom = true;
                    }
                }
                Component line;
                if (format != null && !"<%1$s> %2$s".equals(format)) {
                    String shown = p.getDisplayName();
                    line = net.kyori.adventure.text.serializer.legacy.LegacyComponentSerializer.legacySection().deserialize(String.format(format, shown, legacyMessage));
                } else if (e.renderer() != defaultRenderer) {
                    line = e.renderer().render(p, p.displayName(), msg, Rzmc.server().getConsoleSender());
                } else {
                    line = Component.text("<").append(p.displayName()).append(Component.text("> ")).append(msg);
                }
                StringBuilder recipients = new StringBuilder();
                int count = 0;
                for (Audience au : e.viewers()) {
                    if (au instanceof Player pl && (legacyRecips == null || legacyRecips.contains(pl))) {
                        if (recipients.length() > 0) {
                            recipients.append(',');
                        }
                        recipients.append(pl.getUniqueId());
                        count++;
                    }
                }
                if (count != onlineCount) {
                    custom = true;
                }
                RS.set(GSON.serialize(line) + "\u0001" + (count == onlineCount ? "*" : recipients.toString()));
                return (cancelled ? Ev.CANCELLED : 0) | Ev.HAS_STRING | (custom ? Ev.FLAG_A : 0);
            }
            case Ev.COMMAND_PREPROCESS: {
                PlayerCommandPreprocessEvent e = new PlayerCommandPreprocessEvent(p, a);
                pm.callEvent(e);
                RS.set(e.getMessage());
                return (e.isCancelled() ? Ev.CANCELLED : 0) | Ev.HAS_STRING;
            }
            case Ev.BLOCK_BREAK: {
                Block bl = new RzmcBlock(Rzmc.world(a), i[0], i[1], i[2]);
                BlockBreakEvent e = new BlockBreakEvent(bl, p);
                pm.callEvent(e);
                RD.set(new double[] {e.getExpToDrop()});
                return (e.isCancelled() ? Ev.CANCELLED : 0) | (e.isDropItems() ? 0 : Ev.FLAG_A) | Ev.HAS_DOUBLES;
            }
            case Ev.BLOCK_PLACE: {
                RzmcBlock bl = new RzmcBlock(Rzmc.world(a), i[0], i[1], i[2]);
                RzmcBlock against = new RzmcBlock(Rzmc.world(a), i[4], i[5], i[6]);
                BlockPlaceEvent e = new BlockPlaceEvent(bl, new RzmcBlockState(bl, i[3]), against, item(b, 1), p, true);
                pm.callEvent(e);
                return (e.isCancelled() ? Ev.CANCELLED : 0) | (e.canBuild() ? 0 : Ev.FLAG_A);
            }
            case Ev.PLAYER_INTERACT: {
                Action action = switch (i[3]) {
                    case 0 -> Action.LEFT_CLICK_AIR;
                    case 1 -> Action.LEFT_CLICK_BLOCK;
                    case 2 -> Action.RIGHT_CLICK_AIR;
                    case 3 -> Action.RIGHT_CLICK_BLOCK;
                    default -> Action.PHYSICAL;
                };
                Block bl = i[3] == 0 || i[3] == 2 ? null : new RzmcBlock(Rzmc.world(a), i[0], i[1], i[2]);
                BlockFace face = i[4] >= 0 && i[4] < 6 ? FACES[i[4]] : BlockFace.SELF;
                PlayerInteractEvent e = new PlayerInteractEvent(p, action, item(b, 1), bl, face);
                pm.callEvent(e);
                return (e.useInteractedBlock() == Event.Result.DENY ? Ev.CANCELLED : 0) | (e.useItemInHand() == Event.Result.DENY ? Ev.FLAG_A : 0);
            }
            case Ev.PLAYER_MOVE: {
                Location from = loc(a, d, 0);
                Location to = loc(a, d, 5);
                PlayerMoveEvent e = new PlayerMoveEvent(p, from, to);
                pm.callEvent(e);
                Location t = e.getTo();
                int flags = e.isCancelled() ? Ev.CANCELLED : 0;
                if (t != null && (t.getX() != to.getX() || t.getY() != to.getY() || t.getZ() != to.getZ() || t.getYaw() != to.getYaw() || t.getPitch() != to.getPitch())) {
                    RD.set(new double[] {t.getX(), t.getY(), t.getZ(), t.getYaw(), t.getPitch()});
                    flags |= Ev.HAS_DOUBLES;
                }
                return flags;
            }
            case Ev.PLAYER_TELEPORT: {
                Location from = loc(a, d, 0);
                Location to = loc(b == null || b.isEmpty() ? a : b, d, 5);
                PlayerTeleportEvent.TeleportCause[] causes = PlayerTeleportEvent.TeleportCause.values();
                PlayerTeleportEvent.TeleportCause cause = causes[Math.min(i[0], causes.length - 1)];
                if (cause == PlayerTeleportEvent.TeleportCause.UNKNOWN && from.getWorld() == to.getWorld() && from.getX() == to.getX() && from.getY() == to.getY() && from.getZ() == to.getZ()) {
                    return 0;
                }
                PlayerTeleportEvent e = new PlayerTeleportEvent(p, from, to, cause);
                pm.callEvent(e);
                return e.isCancelled() ? Ev.CANCELLED : 0;
            }
            case Ev.ENTITY_DAMAGE: {
                org.bukkit.entity.Entity victim = Rzmc.anyEntity(new UUID(hi, lo));
                EntityDamageEvent.DamageCause[] causes = EntityDamageEvent.DamageCause.values();
                EntityDamageEvent.DamageCause cause = causes[Math.min(i[0], causes.length - 1)];
                EntityDamageEvent e;
                if (i.length > 1 && i[1] == 1) {
                    org.bukkit.entity.Entity damager = Rzmc.anyEntity(UUID.fromString(b));
                    e = new EntityDamageByEntityEvent(damager, victim, cause, d[0]);
                } else {
                    e = new EntityDamageEvent(victim, cause, d[0]);
                }
                pm.callEvent(e);
                RD.set(new double[] {e.getDamage()});
                return (e.isCancelled() ? Ev.CANCELLED : 0) | Ev.HAS_DOUBLES;
            }
            case Ev.PLAYER_DEATH: {
                List<ItemStack> drops = new ArrayList<>();
                PlayerDeathEvent e = new PlayerDeathEvent(p, org.bukkit.damage.DamageSource.builder(org.bukkit.damage.DamageType.GENERIC).build(), drops, i[0], a.isEmpty() ? null : GSON.deserialize(a), false);
                pm.callEvent(e);
                Component m = e.deathMessage();
                RS.set(m == null ? "" : GSON.serialize(m));
                return (m == null ? Ev.FLAG_A : Ev.HAS_STRING) | (e.getKeepInventory() ? Ev.FLAG_B : 0);
            }
            case Ev.INVENTORY_CLICK: {
                ClickType[] clicks = ClickType.values();
                InventoryClickEvent e = new InventoryClickEvent(Rzmc.inventoryView(p), InventoryType.SlotType.CONTAINER, i[0], clicks[Math.min(i[1], clicks.length - 1)], InventoryAction.PICKUP_ALL);
                pm.callEvent(e);
                return e.isCancelled() ? Ev.CANCELLED : 0;
            }
            case Ev.INVENTORY_OPEN: {
                InventoryOpenEvent e = new InventoryOpenEvent(Rzmc.inventoryView(p));
                pm.callEvent(e);
                return e.isCancelled() ? Ev.CANCELLED : 0;
            }
            case Ev.INVENTORY_CLOSE: {
                pm.callEvent(new InventoryCloseEvent(Rzmc.inventoryView(p)));
                return 0;
            }
            case Ev.SERVER_LIST_PING: {
                String[] mv = b.split("\u0001", 2);
                InetAddress ia = InetAddress.getByName(a);
                final int proto = i.length > 2 ? i[2] : 0;
                com.destroystokyo.paper.network.StatusClient client = (com.destroystokyo.paper.network.StatusClient) java.lang.reflect.Proxy.newProxyInstance(EventBridge.class.getClassLoader(), new Class<?>[] {com.destroystokyo.paper.network.StatusClient.class}, (proxy, m, args) -> switch (m.getName()) {
                    case "getAddress" -> new java.net.InetSocketAddress(ia, 0);
                    case "getProtocolVersion" -> proto;
                    case "getVirtualHost" -> java.util.Optional.empty();
                    case "isLegacy" -> false;
                    case "hashCode" -> System.identityHashCode(proxy);
                    case "equals" -> proxy == args[0];
                    case "toString" -> "StatusClient";
                    default -> null;
                });
                com.destroystokyo.paper.event.server.PaperServerListPingEvent e = new com.destroystokyo.paper.event.server.PaperServerListPingEvent(client, GSON.deserialize(mv[0]), i[0], i[1], mv.length > 1 ? mv[1] : "", proto, null, "");
                pm.callEvent(e);
                RS.set(GSON.serialize(e.motd()) + "\u0001" + e.getVersion());
                RD.set(new double[] {e.getNumPlayers(), e.getMaxPlayers(), e.shouldHidePlayers() ? 1 : 0, e.getProtocolVersion()});
                return (e.isCancelled() ? Ev.CANCELLED : 0) | Ev.HAS_STRING | Ev.HAS_DOUBLES;
            }
            case Ev.PLAYER_LOGIN: {
                PlayerLoginEvent e = new PlayerLoginEvent(p, a, InetAddress.getByName(b));
                pm.callEvent(e);
                RS.set(GSON.serialize(e.kickMessage()));
                return (e.getResult() == PlayerLoginEvent.Result.ALLOWED ? 0 : Ev.CANCELLED) | Ev.HAS_STRING;
            }
            case Ev.ASYNC_PRE_LOGIN: {
                AsyncPlayerPreLoginEvent e = new AsyncPlayerPreLoginEvent(a, InetAddress.getByName(b), new UUID(hi, lo));
                pm.callEvent(e);
                RS.set(GSON.serialize(e.kickMessage()));
                return (e.getLoginResult() == AsyncPlayerPreLoginEvent.Result.ALLOWED ? 0 : Ev.CANCELLED) | Ev.HAS_STRING;
            }
            case Ev.SERVER_LOAD: {
                pm.callEvent(new ServerLoadEvent(i[0] == 0 ? ServerLoadEvent.LoadType.STARTUP : ServerLoadEvent.LoadType.RELOAD));
                return 0;
            }
            case Ev.WORLD_LOAD: {
                pm.callEvent(new WorldLoadEvent(Rzmc.world(a)));
                return 0;
            }
            case Ev.ENTITY_SPAWN: {
                EntitySpawnEvent e = new EntitySpawnEvent(Rzmc.anyEntity(new UUID(hi, lo)));
                pm.callEvent(e);
                return e.isCancelled() ? Ev.CANCELLED : 0;
            }
            case Ev.CREATURE_SPAWN: {
                CreatureSpawnEvent.SpawnReason[] reasons = CreatureSpawnEvent.SpawnReason.values();
                CreatureSpawnEvent e = new CreatureSpawnEvent(Rzmc.livingEntity(new UUID(hi, lo)), reasons[Math.min(i[0], reasons.length - 1)]);
                pm.callEvent(e);
                return e.isCancelled() ? Ev.CANCELLED : 0;
            }
            default:
                return 0;
        }
    }
}
