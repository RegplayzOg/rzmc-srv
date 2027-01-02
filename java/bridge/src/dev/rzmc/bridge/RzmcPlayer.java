package dev.rzmc.bridge;

import org.bukkit.craftbukkit.entity.CraftPlayer;
import java.net.InetSocketAddress;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.serializer.gson.GsonComponentSerializer;
import net.kyori.adventure.text.serializer.legacy.LegacyComponentSerializer;
import org.bukkit.GameMode;
import org.bukkit.Location;
import org.bukkit.Server;
import org.bukkit.World;
import org.bukkit.command.CommandSender;
import org.bukkit.entity.EntityType;
import org.bukkit.entity.Player;
import org.bukkit.event.player.PlayerTeleportEvent;
import io.papermc.paper.threadedregions.scheduler.EntityScheduler;
import org.bukkit.inventory.PlayerInventory;
import org.bukkit.permissions.Permission;
import org.bukkit.permissions.PermissibleBase;
import org.bukkit.permissions.PermissionAttachment;
import org.bukkit.permissions.PermissionAttachmentInfo;
import org.bukkit.plugin.Plugin;

public final class RzmcPlayer extends CraftPlayer {
    private volatile Location lastLocation;
    private volatile InetSocketAddress lastAddress;

    @Override
    protected String rzmcOwner() {
        return "entity|" + id;
    }
    private final UUID id;
    private final long hi;
    private final long lo;
    private final RzmcPlayerInventory inventory;

    RzmcPlayer(UUID id) {
        this.id = id;
        this.hi = id.getMostSignificantBits();
        this.lo = id.getLeastSignificantBits();
        this.perm = new PermissibleBase(this);
        this.inventory = new RzmcPlayerInventory(this);
    }

    long hi() {
        return hi;
    }

    long lo() {
        return lo;
    }

    @Override
    public String getName() {
        String n = Natives.playerName(hi, lo);
        return n == null ? id.toString() : n;
    }

    @Override
    public Component name() {
        return Component.text(getName());
    }

    @Override
    public UUID getUniqueId() {
        return id;
    }

    @Override
    public int getEntityId() {
        return EntityOps.numericId(id);
    }

    @Override
    public EntityType getType() {
        return EntityType.PLAYER;
    }

    @Override
    public boolean isOnline() {
        return Natives.playerName(hi, lo) != null;
    }

    @Override
    public boolean isValid() {
        return isOnline();
    }

    @Override
    public boolean isDead() {
        return getHealth() <= 0;
    }

    @Override
    public Player getPlayer() {
        return this;
    }

    @Override
    public net.kyori.adventure.sound.Sound.Source soundSource() {
        return net.kyori.adventure.sound.Sound.Source.PLAYER;
    }

    @Override
    public Server getServer() {
        return Rzmc.server();
    }

    @Override
    public Player.Spigot spigot() {
        RzmcPlayer self = this;
        return new Player.Spigot() {
            private void send(net.md_5.bungee.api.ChatMessageType type, net.md_5.bungee.api.chat.BaseComponent... parts) {
                if (parts == null || parts.length == 0) {
                    return;
                }
                String json = SpigotSenders.json(parts);
                Natives.playerSend(hi, lo, json, type == net.md_5.bungee.api.ChatMessageType.ACTION_BAR ? 1 : 0);
            }

            @Override
            public InetSocketAddress getRawAddress() {
                return self.getAddress();
            }

            @Override
            public java.util.Set<Player> getHiddenPlayers() {
                java.util.Set<Player> hidden = new java.util.HashSet<>();
                for (Player p : Rzmc.server().getOnlinePlayers()) {
                    if (!self.canSee(p)) {
                        hidden.add(p);
                    }
                }
                return hidden;
            }

            @Override
            public void sendMessage(net.md_5.bungee.api.chat.BaseComponent component) {
                send(net.md_5.bungee.api.ChatMessageType.CHAT, component);
            }

            @Override
            public void sendMessage(net.md_5.bungee.api.chat.BaseComponent... components) {
                send(net.md_5.bungee.api.ChatMessageType.CHAT, components);
            }

            @Override
            public void sendMessage(net.md_5.bungee.api.ChatMessageType type, net.md_5.bungee.api.chat.BaseComponent component) {
                send(type, component);
            }

            @Override
            public void sendMessage(net.md_5.bungee.api.ChatMessageType type, net.md_5.bungee.api.chat.BaseComponent... components) {
                send(type, components);
            }

            @Override
            public void sendMessage(net.md_5.bungee.api.ChatMessageType type, UUID sender, net.md_5.bungee.api.chat.BaseComponent component) {
                send(type, component);
            }

            @Override
            public void sendMessage(net.md_5.bungee.api.ChatMessageType type, UUID sender, net.md_5.bungee.api.chat.BaseComponent... components) {
                send(type, components);
            }

            @Override
            public int getPing() {
                return self.getPing();
            }
        };
    }

    @Override
    public void sendMessage(String message) {
        Natives.playerSend(hi, lo, GsonComponentSerializer.gson().serialize(LegacyComponentSerializer.legacySection().deserialize(message)), 0);
    }

    @Override
    public void sendMessage(String... messages) {
        for (String m : messages) {
            sendMessage(m);
        }
    }

    @Override
    public void sendMessage(UUID sender, String message) {
        sendMessage(message);
    }

    @Override
    public void sendMessage(UUID sender, String... messages) {
        sendMessage(messages);
    }

    @Override
    public void sendMessage(Component message) {
        Natives.playerSend(hi, lo, GsonComponentSerializer.gson().serialize(message), 0);
    }

    @Override
    public void sendActionBar(Component message) {
        Natives.playerSend(hi, lo, GsonComponentSerializer.gson().serialize(message), 1);
    }

    @Override
    public void sendRawMessage(String message) {
        sendMessage(message);
    }

    @Override
    public void sendRawMessage(UUID sender, String message) {
        sendMessage(message);
    }

    @Override
    public void updateCommands() {
    }

    @Override
    public boolean isOp() {
        return Natives.playerIsOp(hi, lo);
    }

    @Override
    public void setOp(boolean value) {
        Natives.playerSetOp(hi, lo, value);
        perm.recalculatePermissions();
    }

    @Override
    public boolean isPermissionSet(String name) {
        return perm.isPermissionSet(name) || Natives.playerHostPermission(hi, lo, name);
    }

    @Override
    public boolean isPermissionSet(Permission p) {
        return isPermissionSet(p.getName());
    }

    @Override
    public boolean hasPermission(String name) {
        return perm.hasPermission(name) || hostGrants(name);
    }

    @Override
    public boolean hasPermission(Permission p) {
        return perm.hasPermission(p) || hostGrants(p.getName());
    }

    private boolean hostGrants(String name) {
        return !perm.isPermissionSet(name) && org.bukkit.Bukkit.getPluginManager().getPermission(name) == null && Natives.playerHostPermission(hi, lo, name);
    }

    @Override
    public PermissionAttachment addAttachment(Plugin plugin, String name, boolean value) {
        return perm.addAttachment(plugin, name, value);
    }

    @Override
    public PermissionAttachment addAttachment(Plugin plugin) {
        return perm.addAttachment(plugin);
    }

    @Override
    public PermissionAttachment addAttachment(Plugin plugin, String name, boolean value, int ticks) {
        return perm.addAttachment(plugin, name, value, ticks);
    }

    @Override
    public PermissionAttachment addAttachment(Plugin plugin, int ticks) {
        return perm.addAttachment(plugin, ticks);
    }

    @Override
    public void removeAttachment(PermissionAttachment attachment) {
        perm.removeAttachment(attachment);
    }

    @Override
    public void recalculatePermissions() {
        perm.recalculatePermissions();
    }

    @Override
    public Set<PermissionAttachmentInfo> getEffectivePermissions() {
        return perm.getEffectivePermissions();
    }

    @Override
    public Location getLocation() {
        Location now = EntityOps.location(id);
        if (now == null) {
            Location kept = lastLocation;
            return kept == null ? null : kept.clone();
        }
        lastLocation = now.clone();
        return now;
    }

    private boolean flatPose() {
        return isSwimming() || isGliding();
    }

    @Override
    public double getWidth() {
        return 0.6;
    }

    @Override
    public double getHeight() {
        return flatPose() ? 0.6 : isSneaking() ? 1.5 : 1.8;
    }

    @Override
    public org.bukkit.util.BoundingBox getBoundingBox() {
        return EntitySizes.box(getLocation(), getWidth(), getHeight());
    }

    @Override
    public double getEyeHeight() {
        return flatPose() ? 0.4 : isSneaking() ? 1.27 : 1.62;
    }

    @Override
    public double getEyeHeight(boolean ignorePose) {
        return ignorePose ? 1.62 : getEyeHeight();
    }

    @Override
    public Location getEyeLocation() {
        Location at = getLocation();
        return at == null ? null : at.add(0, getEyeHeight(), 0);
    }

    @Override
    public World getWorld() {
        World world = EntityOps.world(id);
        if (world == null) {
            Location kept = lastLocation;
            return kept == null ? null : kept.getWorld();
        }
        return world;
    }

    @Override
    public boolean teleport(Location location) {
        return teleport(location, PlayerTeleportEvent.TeleportCause.PLUGIN);
    }

    @Override
    public boolean teleport(Location location, PlayerTeleportEvent.TeleportCause cause) {
        if (location.getWorld() == null) {
            throw new IllegalArgumentException("location.world");
        }
        return Natives.playerTeleport(hi, lo, location.getWorld().getName(), location.getX(), location.getY(), location.getZ(), location.getYaw(), location.getPitch());
    }

    @Override
    public boolean teleport(org.bukkit.entity.Entity destination) {
        return teleport(destination.getLocation());
    }

    @Override
    public CompletableFuture<Boolean> teleportAsync(Location location) {
        return CompletableFuture.completedFuture(teleport(location));
    }

    @Override
    public GameMode getGameMode() {
        return switch (Natives.playerGameMode(hi, lo)) {
            case 1 -> GameMode.CREATIVE;
            case 2 -> GameMode.ADVENTURE;
            case 3 -> GameMode.SPECTATOR;
            default -> GameMode.SURVIVAL;
        };
    }

    @Override
    public void setGameMode(GameMode mode) {
        Natives.playerSetGameMode(hi, lo, mode.ordinal() == GameMode.CREATIVE.ordinal() ? 1 : mode == GameMode.ADVENTURE ? 2 : mode == GameMode.SPECTATOR ? 3 : 0);
    }

    @Override
    public double getHealth() {
        return Natives.playerHealth(hi, lo);
    }

    @Override
    public void setHealth(double health) {
        Natives.playerSetHealth(hi, lo, health);
    }

    @Override
    public double getMaxHealth() {
        return 20.0;
    }

    @Override
    public int getFoodLevel() {
        return Natives.playerFood(hi, lo);
    }

    @Override
    public void kickPlayer(String message) {
        Natives.playerKick(hi, lo, GsonComponentSerializer.gson().serialize(message == null ? Component.empty() : LegacyComponentSerializer.legacySection().deserialize(message)));
    }

    @Override
    public void kick() {
        Natives.playerKick(hi, lo, GsonComponentSerializer.gson().serialize(Component.translatable("multiplayer.disconnect.kicked")));
    }

    @Override
    public void kick(Component message) {
        Natives.playerKick(hi, lo, GsonComponentSerializer.gson().serialize(message == null ? Component.empty() : message));
    }

    @Override
    public EntityScheduler getScheduler() {
        return Rzmc.scheduler().entity();
    }

    @Override
    public PlayerInventory getInventory() {
        return inventory;
    }

    @Override
    public InetSocketAddress getAddress() {
        String a = Natives.playerAddress(hi, lo);
        if (a == null) {
            return lastAddress;
        }
        int colon = a.lastIndexOf(':');
        lastAddress = new InetSocketAddress(a.substring(0, colon), Integer.parseInt(a.substring(colon + 1)));
        return lastAddress;
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof org.bukkit.entity.Entity e && e.getUniqueId().equals(id);
    }

    @Override
    public int hashCode() {
        return id.hashCode();
    }

    @Override
    public String toString() {
        return "CraftPlayer{name=" + getName() + "}";
    }

    @Override
    public void setMetadata(String key, org.bukkit.metadata.MetadataValue value) {
        Extras.setMetadata(rzmcOwner(), key, value);
    }

    @Override
    public java.util.List<org.bukkit.metadata.MetadataValue> getMetadata(String key) {
        return Extras.getMetadata(rzmcOwner(), key);
    }

    @Override
    public boolean hasMetadata(String key) {
        return Extras.hasMetadata(rzmcOwner(), key);
    }

    @Override
    public void removeMetadata(String key, org.bukkit.plugin.Plugin plugin) {
        Extras.removeMetadata(rzmcOwner(), key, plugin);
    }

    @Override
    public org.bukkit.persistence.PersistentDataContainer getPersistentDataContainer() {
        return RzmcPdc.holder("entity", getUniqueId().toString());
    }

    private static final GsonComponentSerializer GSON = GsonComponentSerializer.gson();
    private final java.util.Set<String> channels = java.util.concurrent.ConcurrentHashMap.newKeySet();
    private org.bukkit.scoreboard.Scoreboard scoreboard;
    private final java.util.ArrayDeque<org.bukkit.conversations.Conversation> conversationQueue = new java.util.ArrayDeque<>();
    private org.bukkit.inventory.InventoryView openView;
    private org.bukkit.inventory.ItemStack cursor;

    @Override
    public void addChannel(String c) {
        channels.add(c);
    }

    @Override
    public void removeChannel(String c) {
        channels.remove(c);
    }

    @Override
    public java.util.Set<String> getListeningPluginChannels() {
        return java.util.Collections.unmodifiableSet(new java.util.HashSet<>(channels));
    }

    @Override
    public void sendPluginMessage(Plugin source, String channel, byte[] message) {
        org.bukkit.plugin.messaging.StandardMessenger.validatePluginMessage(Rzmc.server().getMessenger(), source, channel, message);
        if (channels.contains(channel) || channels.isEmpty()) {
            Ops.call("player.plugin_message", id.toString(), channel, java.util.Base64.getEncoder().encodeToString(message));
        }
    }

    @Override
    public org.bukkit.scoreboard.Scoreboard getScoreboard() {
        return scoreboard == null ? Scoreboards.mainBoard() : scoreboard;
    }

    @Override
    public void setScoreboard(org.bukkit.scoreboard.Scoreboard board) {
        if (board == null) {
            throw new IllegalArgumentException("Scoreboard cannot be null");
        }
        scoreboard = board;
        Ops.call("player.scoreboard", id.toString(), board == Scoreboards.mainBoard() ? "main" : "custom");
    }

    @Override
    public boolean isConversing() {
        return !conversationQueue.isEmpty();
    }

    @Override
    public void acceptConversationInput(String input) {
        if (!conversationQueue.isEmpty()) {
            try {
                conversationQueue.getFirst().acceptInput(input);
            } catch (Throwable t) {
                Rzmc.logServer(4, "Error handling conversation input: " + t);
            }
        }
    }

    @Override
    public boolean beginConversation(org.bukkit.conversations.Conversation c) {
        if (!conversationQueue.contains(c)) {
            boolean first = conversationQueue.isEmpty();
            conversationQueue.addLast(c);
            if (first) {
                Rzmc.conversationDelta(1);
            }
            if (conversationQueue.getFirst() == c) {
                c.begin();
                c.outputNextPrompt();
            }
        }
        return true;
    }

    @Override
    public void abandonConversation(org.bukkit.conversations.Conversation c) {
        abandonConversation(c, new org.bukkit.conversations.ConversationAbandonedEvent(c, new org.bukkit.conversations.ManuallyAbandonedConversationCanceller()));
    }

    @Override
    public void abandonConversation(org.bukkit.conversations.Conversation c, org.bukkit.conversations.ConversationAbandonedEvent details) {
        if (conversationQueue.isEmpty()) {
            return;
        }
        if (conversationQueue.getFirst() == c) {
            c.abandon(details);
        }
        if (conversationQueue.remove(c) && conversationQueue.isEmpty()) {
            Rzmc.conversationDelta(-1);
        }
        if (!conversationQueue.isEmpty()) {
            conversationQueue.getFirst().outputNextPrompt();
        }
    }

    @Override
    public org.bukkit.inventory.InventoryView getOpenInventory() {
        return openView != null ? openView : InventoryViews.of(this);
    }

    @Override
    public org.bukkit.inventory.InventoryView openInventory(org.bukkit.inventory.Inventory inv) {
        if (inv == null) {
            return null;
        }
        org.bukkit.inventory.InventoryView v = InventoryViews.open(this, inv, inv instanceof RzmcInventory w ? w.title() : Component.text("Inventory"));
        openInventory(v);
        return openView == v ? v : null;
    }

    @Override
    public void openInventory(org.bukkit.inventory.InventoryView view) {
        org.bukkit.event.inventory.InventoryOpenEvent e = new org.bukkit.event.inventory.InventoryOpenEvent(view);
        Rzmc.pluginManager().callEvent(e);
        if (e.isCancelled()) {
            return;
        }
        if (openView != null) {
            closeInventory();
        }
        openView = view;
        org.bukkit.inventory.Inventory top = view.getTopInventory();
        if (top instanceof RzmcInventory w) {
            w.viewerOpened(this);
            Ops.call("player.open_inventory", id.toString(), Long.toString(w.invId()), top.getType().name(), Integer.toString(top.getSize()), GSON.serialize(view.title()), ItemCodec.listJson(top.getContents()));
        } else {
            Ops.call("player.open_inventory", id.toString(), "0", top.getType().name(), Integer.toString(top.getSize()), GSON.serialize(view.title()), "[]");
        }
    }

    @Override
    public void closeInventory() {
        org.bukkit.inventory.InventoryView v = openView;
        if (v == null) {
            return;
        }
        openView = null;
        Rzmc.pluginManager().callEvent(new org.bukkit.event.inventory.InventoryCloseEvent(v));
        if (v.getTopInventory() instanceof RzmcInventory w) {
            w.viewerClosed(this);
        }
        Ops.call("player.close_inventory", id.toString());
    }

    @Override
    public void closeInventory(org.bukkit.event.inventory.InventoryCloseEvent.Reason reason) {
        closeInventory();
    }

    void adoptView(org.bukkit.inventory.InventoryView view) {
        openView = view;
    }

    void clearOpenView() {
        org.bukkit.inventory.InventoryView v = openView;
        openView = null;
        if (v != null && v.getTopInventory() instanceof RzmcInventory w) {
            w.viewerClosed(this);
        }
    }

    @Override
    public org.bukkit.inventory.ItemStack getItemOnCursor() {
        return cursor == null ? new org.bukkit.inventory.ItemStack(org.bukkit.Material.AIR) : cursor;
    }

    @Override
    public void setItemOnCursor(org.bukkit.inventory.ItemStack item) {
        cursor = item;
    }

    @Override
    public void sendMessage(Component message, net.kyori.adventure.chat.ChatType.Bound bound) {
        sendMessage(message);
    }

    @Override
    public void showTitle(net.kyori.adventure.title.Title title) {
        net.kyori.adventure.title.Title.Times t = title.times();
        long in = t == null ? 10 : t.fadeIn().toMillis() / 50;
        long stay = t == null ? 70 : t.stay().toMillis() / 50;
        long out = t == null ? 20 : t.fadeOut().toMillis() / 50;
        Ops.call("player.title", id.toString(), GSON.serialize(title.title()), GSON.serialize(title.subtitle()), Long.toString(in), Long.toString(stay), Long.toString(out));
    }

    @Override
    public <T> void sendTitlePart(net.kyori.adventure.title.TitlePart<T> part, T value) {
        if (part == net.kyori.adventure.title.TitlePart.TITLE) {
            Ops.call("player.title_part", id.toString(), "title", GSON.serialize((Component) value));
        } else if (part == net.kyori.adventure.title.TitlePart.SUBTITLE) {
            Ops.call("player.title_part", id.toString(), "subtitle", GSON.serialize((Component) value));
        } else if (part == net.kyori.adventure.title.TitlePart.TIMES) {
            net.kyori.adventure.title.Title.Times t = (net.kyori.adventure.title.Title.Times) value;
            Ops.call("player.title_part", id.toString(), "times", t.fadeIn().toMillis() / 50 + "," + t.stay().toMillis() / 50 + "," + t.fadeOut().toMillis() / 50);
        }
    }

    @Override
    public void clearTitle() {
        Ops.call("player.title_clear", id.toString(), "false");
    }

    @Override
    public void resetTitle() {
        Ops.call("player.title_clear", id.toString(), "true");
    }

    @Override
    public void sendPlayerListHeader(Component header) {
        Ops.call("player.tab_list", id.toString(), GSON.serialize(header), "");
    }

    @Override
    public void sendPlayerListFooter(Component footer) {
        Ops.call("player.tab_list", id.toString(), "", GSON.serialize(footer));
    }

    @Override
    public void sendPlayerListHeaderAndFooter(Component header, Component footer) {
        Ops.call("player.tab_list", id.toString(), GSON.serialize(header), GSON.serialize(footer));
    }

    @Override
    public void showBossBar(net.kyori.adventure.bossbar.BossBar bar) {
        pushBar(bar, "add");
        if (bars.add(bar)) {
            bar.addListener(new net.kyori.adventure.bossbar.BossBar.Listener() {
                @Override
                public void bossBarNameChanged(net.kyori.adventure.bossbar.BossBar b, Component o, Component n) {
                    pushBar(b, "update");
                }

                @Override
                public void bossBarProgressChanged(net.kyori.adventure.bossbar.BossBar b, float o, float n) {
                    pushBar(b, "update");
                }

                @Override
                public void bossBarColorChanged(net.kyori.adventure.bossbar.BossBar b, net.kyori.adventure.bossbar.BossBar.Color o, net.kyori.adventure.bossbar.BossBar.Color n) {
                    pushBar(b, "update");
                }

                @Override
                public void bossBarOverlayChanged(net.kyori.adventure.bossbar.BossBar b, net.kyori.adventure.bossbar.BossBar.Overlay o, net.kyori.adventure.bossbar.BossBar.Overlay n) {
                    pushBar(b, "update");
                }

                @Override
                public void bossBarFlagsChanged(net.kyori.adventure.bossbar.BossBar b, java.util.Set<net.kyori.adventure.bossbar.BossBar.Flag> a, java.util.Set<net.kyori.adventure.bossbar.BossBar.Flag> r) {
                    pushBar(b, "update");
                }
            });
        }
    }

    private final java.util.Set<net.kyori.adventure.bossbar.BossBar> bars = java.util.concurrent.ConcurrentHashMap.newKeySet();

    private void pushBar(net.kyori.adventure.bossbar.BossBar b, String action) {
        if (action.equals("update") && !bars.contains(b)) {
            return;
        }
        StringBuilder fl = new StringBuilder();
        for (net.kyori.adventure.bossbar.BossBar.Flag f : b.flags()) {
            fl.append(fl.length() == 0 ? "" : ",").append(f.name());
        }
        Ops.call("player.bossbar", id.toString(), Integer.toString(System.identityHashCode(b)), action, GSON.serialize(b.name()), Float.toString(b.progress()), b.color().name(), b.overlay().name(), fl.toString());
    }

    @Override
    public void hideBossBar(net.kyori.adventure.bossbar.BossBar bar) {
        bars.remove(bar);
        pushBar(bar, "remove");
    }

    @Override
    public void playSound(net.kyori.adventure.sound.Sound sound) {
        Location l = getLocation();
        playSound(sound, l.getX(), l.getY(), l.getZ());
    }

    @Override
    public void playSound(net.kyori.adventure.sound.Sound sound, double x, double y, double z) {
        Ops.call("player.sound", id.toString(), sound.name().asString(), sound.source().name(), Float.toString(sound.volume()), Float.toString(sound.pitch()), Double.toString(x), Double.toString(y), Double.toString(z), sound.seed().isPresent() ? Long.toString(sound.seed().getAsLong()) : "");
    }

    @Override
    public void playSound(net.kyori.adventure.sound.Sound sound, net.kyori.adventure.sound.Sound.Emitter emitter) {
        if (emitter == net.kyori.adventure.sound.Sound.Emitter.self()) {
            playSound(sound);
        } else if (emitter instanceof org.bukkit.entity.Entity e) {
            Location l = e.getLocation();
            playSound(sound, l.getX(), l.getY(), l.getZ());
        }
    }

    @Override
    public void stopSound(net.kyori.adventure.sound.Sound sound) {
        Ops.call("player.stop_sound", id.toString(), sound.name().asString(), sound.source().name());
    }

    @Override
    public void stopSound(net.kyori.adventure.sound.SoundStop stop) {
        Ops.call("player.stop_sound", id.toString(), stop.sound() == null ? "" : stop.sound().asString(), stop.source() == null ? "" : stop.source().name());
    }

    @Override
    public void openBook(net.kyori.adventure.inventory.Book book) {
        StringBuilder sb = new StringBuilder("[");
        for (int i = 0; i < book.pages().size(); i++) {
            sb.append(i > 0 ? "," : "").append(GSON.serialize(book.pages().get(i)));
        }
        sb.append(']');
        Ops.call("player.open_book", id.toString(), GSON.serialize(book.title()), GSON.serialize(book.author()), sb.toString());
    }

    @Override
    public void showDialog(net.kyori.adventure.dialog.DialogLike dialog) {
        RzmcDialogs.show(id, dialog);
    }

    @Override
    public void closeDialog() {
        Ops.call("player.close_dialog", id.toString());
    }

    @Override
    public void clearResourcePacks() {
        Ops.call("player.clear_resource_packs", id.toString());
    }

    @Override
    public boolean addPotionEffect(org.bukkit.potion.PotionEffect effect) {
        return LivingOps.addEffect(getUniqueId(), effect, true);
    }

    @Override
    public boolean addPotionEffect(org.bukkit.potion.PotionEffect effect, boolean force) {
        return LivingOps.addEffect(getUniqueId(), effect, force);
    }

    @Override
    public boolean addPotionEffects(java.util.Collection<org.bukkit.potion.PotionEffect> effects) {
        return LivingOps.addEffects(getUniqueId(), effects);
    }

    @Override
    public boolean hasPotionEffect(org.bukkit.potion.PotionEffectType type) {
        return LivingOps.effect(getUniqueId(), type) != null;
    }

    @Override
    public org.bukkit.potion.PotionEffect getPotionEffect(org.bukkit.potion.PotionEffectType type) {
        return LivingOps.effect(getUniqueId(), type);
    }

    @Override
    public void removePotionEffect(org.bukkit.potion.PotionEffectType type) {
        LivingOps.removeEffect(getUniqueId(), type);
    }

    @Override
    public java.util.Collection<org.bukkit.potion.PotionEffect> getActivePotionEffects() {
        return LivingOps.effects(getUniqueId());
    }

    @Override
    public boolean clearActivePotionEffects() {
        boolean any = !LivingOps.effects(getUniqueId()).isEmpty();
        LivingOps.clearEffects(getUniqueId());
        return any;
    }

    @Override
    public org.bukkit.attribute.AttributeInstance getAttribute(org.bukkit.attribute.Attribute attribute) {
        return LivingOps.attribute(getUniqueId(), attribute);
    }

    private EnderInventory ender;

    @Override
    public org.bukkit.inventory.Inventory getEnderChest() {
        if (ender == null) {
            ender = new EnderInventory(this);
        }
        return ender;
    }

    @Override
    public long getFirstPlayed() {
        long t = Lists.playerFileTime(id, true);
        return t == 0L ? System.currentTimeMillis() : t;
    }

    @Override
    public long getLastPlayed() {
        return System.currentTimeMillis();
    }

    @Override
    public long getLastLogin() {
        return getLastPlayed();
    }

    @Override
    public long getLastSeen() {
        return getLastPlayed();
    }

    @Override
    public boolean hasPlayedBefore() {
        return Lists.playerFileTime(id, false) != 0L;
    }

    @Override
    public boolean isConnected() {
        return true;
    }

    @Override
    public boolean isBanned() {
        return Lists.Bans.profile().isBanned(getPlayerProfile());
    }

    @Override
    public boolean isWhitelisted() {
        return Lists.isWhitelisted(id);
    }

    @Override
    public void setWhitelisted(boolean value) {
        Lists.setWhitelisted(id, getName(), value);
    }

    @Override
    public com.destroystokyo.paper.profile.PlayerProfile getPlayerProfile() {
        RzmcProfile profile = new RzmcProfile(id, getName());
        String textures = Ops.call("player.profile_get", id.toString());
        if (textures != null) {
            int bar = textures.indexOf('|');
            if (bar > 0) {
                String signature = textures.substring(bar + 1);
                profile.setProperty(new com.destroystokyo.paper.profile.ProfileProperty("textures", textures.substring(0, bar), signature.isEmpty() ? null : signature));
            }
        }
        return profile;
    }

    @Override
    public org.bukkit.inventory.EntityEquipment getEquipment() {
        return Equipment35.of(this);
    }

    @Override
    public java.util.Locale locale() {
        String l = getLocale();
        return l == null || l.isEmpty() ? java.util.Locale.ENGLISH : java.util.Locale.forLanguageTag(l.replace('_', '-'));
    }

    @Override
    public java.util.concurrent.CompletableFuture<Boolean> teleportAsync(Location location, org.bukkit.event.player.PlayerTeleportEvent.TeleportCause cause, io.papermc.paper.entity.TeleportFlag... flags) {
        return java.util.concurrent.CompletableFuture.completedFuture(teleport(location, cause, flags));
    }

    @Override
    public boolean spawnAt(Location location, org.bukkit.event.entity.CreatureSpawnEvent.SpawnReason reason) {
        return World36.spawnAtReal(this, location, reason);
    }

    @Override
    public void addAdditionalAlliedRule(net.kyori.adventure.key.Key a0, java.util.function.Predicate<org.bukkit.entity.Entity> a1) {
        Ops36.addRule(getUniqueId(), a0, a1);
    }

    @Override
    public java.util.Map<net.kyori.adventure.key.Key, java.util.function.Predicate<org.bukkit.entity.Entity>> getAdditionalAlliedRules() {
        return Ops36.rules(getUniqueId());
    }

    @Override
    public void removeAdditionalAlliedRule(net.kyori.adventure.key.Key a0) {
        Ops36.removeRule(getUniqueId(), a0);
    }

    @Override
    public void removeAdditionalAlliedRule(net.kyori.adventure.key.Namespaced a0) {
        Ops36.removeRule(getUniqueId(), a0);
    }

    @Override
    public boolean isAlliedTo(org.bukkit.entity.Entity a0) {
        return Ops36.allied(getUniqueId(), a0, Bag.asBool(Props.forward(rzmcOwner(), "isAlliedTo", "Entity#isAlliedTo(Entity)", new Object[] {a0}, boolean.class, null)));
    }

    @Override
    public org.bukkit.event.entity.EntityDamageEvent getLastDamageCause() {
        return Ops36.lastDamage(this);
    }

    @Override
    public void setLastDamageCause(org.bukkit.event.entity.EntityDamageEvent a0) {
        Ops36.setLastDamage(this, a0);
    }

    @Override
    public boolean isInvulnerableTo(org.bukkit.damage.DamageSource a0) {
        return Ops36.invulnerableTo(this, a0);
    }

    @Override
    public org.bukkit.entity.EntitySnapshot createSnapshot() {
        return Ops36.snapshot(this);
    }

    @Override
    public <T> T getData(io.papermc.paper.datacomponent.DataComponentType.Valued<T> a0) {
        return Ops36.componentValue(this, a0);
    }

    @Override
    public <T> T getDataOrDefault(io.papermc.paper.datacomponent.DataComponentType.Valued<? extends T> a0, T a1) {
        T v = Ops36.componentValue(this, a0);
        return v != null ? v : a1;
    }

    @Override
    public boolean hasData(io.papermc.paper.datacomponent.DataComponentType a0) {
        return Ops36.hasComponent(this, a0);
    }

    @Override
    public io.papermc.paper.world.damagesource.CombatTracker getCombatTracker() {
        return Ops36.combatTracker(this);
    }

    @Override
    public <T> T getMemory(org.bukkit.entity.memory.MemoryKey<T> a0) {
        return Ops36.getMemory(this, a0);
    }

    @Override
    public <T> void setMemory(org.bukkit.entity.memory.MemoryKey<T> a0, T a1) {
        Ops36.setMemory(this, a0, a1);
    }

    @Override
    public java.net.SocketAddress getSocketAddress() {
        return Ops36.clientAddress(this);
    }

    @Override
    public java.net.InetSocketAddress getHAProxyAddress() {
        return Ops36.haproxy(this);
    }

    @Override
    public java.net.InetSocketAddress getVirtualHost() {
        return Ops36.virtualHost(this);
    }

    @Override
    public boolean isTransferred() {
        return Ops36.transferred(this);
    }

    @Override
    public boolean isAllowingServerListings() {
        return Ops36.allowListing(this);
    }

    @Override
    public java.time.Duration getIdleDuration() {
        return Ops36.idle(this);
    }

    @Override
    public org.bukkit.event.player.PlayerResourcePackStatusEvent.Status getResourcePackStatus() {
        return (org.bukkit.event.player.PlayerResourcePackStatusEvent.Status) Ops36.resourcePackStatus(this);
    }

    @Override
    public <T> T getClientOption(com.destroystokyo.paper.ClientOption<T> a0) {
        return Ops36.clientOption(this, a0);
    }

    @Override
    public org.bukkit.Input getCurrentInput() {
        return Ops36.currentInput(this);
    }

    @Override
    public java.util.Set<org.bukkit.Chunk> getSentChunks() {
        return Ops36.sentChunks(this);
    }

    @Override
    public io.papermc.paper.connection.PlayerGameConnection getConnection() {
        return Ops36.connection(this);
    }

    @Override
    public java.util.concurrent.CompletableFuture<byte[]> retrieveCookie(org.bukkit.NamespacedKey a0) {
        return Ops36.retrieveCookie(this, a0);
    }

    @Override
    public void storeCookie(org.bukkit.NamespacedKey a0, byte[] a1) {
        Ops36.storeCookie(this, a0, a1);
    }

    @Override
    public org.bukkit.advancement.AdvancementProgress getAdvancementProgress(org.bukkit.advancement.Advancement a0) {
        return Ops36.progress(this, a0);
    }

    @Override
    public org.bukkit.WorldBorder getWorldBorder() {
        return Ops36.worldBorder(this);
    }

    @Override
    public void setWorldBorder(org.bukkit.WorldBorder a0) {
        Ops36.setWorldBorder(this, a0);
    }

    @Override
    public void sendLinks(org.bukkit.ServerLinks a0) {
        Ops36.sendLinks(this, a0);
    }

    @Override
    public void sendBlockChanges(java.util.Collection<org.bukkit.block.BlockState> a0) {
        Ops36.sendBlockChanges(this, a0);
    }

    @Override
    public void sendMultiBlockChange(java.util.Map<? extends io.papermc.paper.math.Position, org.bukkit.block.data.BlockData> a0) {
        Ops36.sendMultiBlockChange(this, a0);
    }

    @Override
    public void sendBlockUpdate(org.bukkit.Location a0, org.bukkit.block.TileState a1) throws java.lang.IllegalArgumentException {
        Ops36.sendBlockUpdate(this, a0, a1);
    }

    @Override
    public void playNote(org.bukkit.Location a0, org.bukkit.Instrument a1, org.bukkit.Note a2) {
        Ops36.playNote(this, a0, a1, a2);
    }

    @Override
    public void openSign(org.bukkit.block.Sign a0, org.bukkit.block.sign.Side a1) {
        Ops36.openSign(this, a0, a1);
    }

    @Override
    public void openVirtualSign(io.papermc.paper.math.Position a0, org.bukkit.block.sign.Side a1) {
        Ops36.openVirtualSign(this, a0, a1);
    }

    @Override
    public boolean setWindowProperty(org.bukkit.inventory.InventoryView.Property a0, int a1) {
        return Ops36.setWindowProperty(this, a0, a1);
    }

    @Override
    public void sendPotionEffectChange(org.bukkit.entity.LivingEntity a0, org.bukkit.potion.PotionEffect a1) {
        Ops36.sendPotionEffectChange(this, a0, a1);
    }

    @Override
    public net.kyori.adventure.util.TriState hasFlyingFallDamage() {
        return Ops36.flyingFallDamage(this);
    }

    @Override
    public void setFlyingFallDamage(net.kyori.adventure.util.TriState a0) {
        Ops36.setFlyingFallDamage(this, a0);
    }

    @Override
    public void loadData() {
        Ops36.loadData(this);
    }

    @Override
    public void setPlayerProfile(com.destroystokyo.paper.profile.PlayerProfile a0) {
        Ops36.setPlayerProfile(this, a0);
    }

    @Override
    public org.bukkit.entity.Entity getShoulderEntityLeft() {
        return Ops36.shoulder(this, true);
    }

    @Override
    public org.bukkit.entity.Entity getShoulderEntityRight() {
        return Ops36.shoulder(this, false);
    }

    @Override
    public io.papermc.paper.entity.PlayerPostEffects postEffects() {
        return Ops36.postEffects(this);
    }

    @Override
    public void showTitle(net.md_5.bungee.api.chat.BaseComponent a0) {
        Ops36.showTitle(this, new net.md_5.bungee.api.chat.BaseComponent[] {a0}, null, 10, 70, 20);
    }

    @Override
    public void showTitle(net.md_5.bungee.api.chat.BaseComponent a0, net.md_5.bungee.api.chat.BaseComponent a1, int a2, int a3, int a4) {
        Ops36.showTitle(this, new net.md_5.bungee.api.chat.BaseComponent[] {a0}, new net.md_5.bungee.api.chat.BaseComponent[] {a1}, a2, a3, a4);
    }

    @Override
    public void showTitle(net.md_5.bungee.api.chat.BaseComponent[] a0) {
        Ops36.showTitle(this, a0, null, 10, 70, 20);
    }

    @Override
    public void showTitle(net.md_5.bungee.api.chat.BaseComponent[] a0, net.md_5.bungee.api.chat.BaseComponent[] a1, int a2, int a3, int a4) {
        Ops36.showTitle(this, a0, a1, a2, a3, a4);
    }

    @Override
    public void updateTitle(com.destroystokyo.paper.Title a0) {
        Ops36.updateTitle(this, a0);
    }

    @Override
    public void setSubtitle(net.md_5.bungee.api.chat.BaseComponent a0) {
        Ops36.setSubtitle(this, a0);
    }

    @Override
    public void setSubtitle(net.md_5.bungee.api.chat.BaseComponent[] a0) {
        Ops36.setSubtitle(this, a0);
    }

    @Override
    public Iterable<? extends net.kyori.adventure.bossbar.BossBar> activeBossBars() {
        return java.util.List.copyOf(bars);
    }

    @Override
    public org.bukkit.inventory.InventoryView openMerchant(org.bukkit.inventory.Merchant a0, boolean a1) {
        return Ops36.openMerchant(this, a0, a1);
    }

    @Override
    public void sendMap(org.bukkit.map.MapView a0) {
        Ops36.sendMap(this, a0);
    }
}
