package dev.rzmc.bridge;

import io.netty.channel.ChannelDuplexHandler;
import io.netty.channel.ChannelHandlerContext;
import io.netty.channel.ChannelInboundHandlerAdapter;
import io.netty.channel.ChannelPromise;
import io.netty.channel.embedded.EmbeddedChannel;
import java.util.ArrayList;
import java.util.Collections;
import java.util.EnumSet;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ScheduledThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import net.minecraft.network.Connection;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.game.ClientboundPlayerInfoRemovePacket;
import net.minecraft.network.protocol.game.ClientboundPlayerInfoUpdatePacket;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.level.GameType;

public final class NmsBridge {
    private static final Map<UUID, Handle> HANDLES = new ConcurrentHashMap<>();
    private static final List<String> BATCH = new ArrayList<>();
    private static final AtomicBoolean FLUSH_PENDING = new AtomicBoolean();
    private static ScheduledThreadPoolExecutor exec;
    private static volatile Thread execThread;
    private static boolean mirroring;

    private NmsBridge() {
    }

    private static final class Handle {
        final ServerPlayer player;
        final EmbeddedChannel channel;
        final Set<UUID> mirrored = new HashSet<>();
        List<String> lastNames = List.of();

        Handle(UUID id) {
            channel = new EmbeddedChannel();
            channel.pipeline().addFirst("rzmc_sink", new Sink(id));
            channel.pipeline().addLast("packet_handler", new ChannelInboundHandlerAdapter());
            player = new ServerPlayer(id, new Connection(channel));
        }
    }

    private static final class Sink extends ChannelDuplexHandler {
        private final UUID id;

        Sink(UUID id) {
            this.id = id;
        }

        @Override
        @SuppressWarnings("rawtypes")
        public void write(ChannelHandlerContext ctx, Object msg, ChannelPromise promise) {
            if (!mirroring && msg instanceof Packet p) {
                p.rzmcSend(id);
            }
            promise.setSuccess();
        }
    }

    public static ServerPlayer handle(UUID id) {
        Handle h = HANDLES.computeIfAbsent(id, Handle::new);
        start();
        return h.player;
    }

    public static void emit(String op, String... args) {
        if (Thread.currentThread() != execThread) {
            Ops.call(op, args);
            return;
        }
        BATCH.add(op);
        BATCH.add(Integer.toString(args.length));
        Collections.addAll(BATCH, args);
    }

    public static void send(UUID id, io.netty.channel.Channel channel, Packet<?> packet) {
        start();
        exec.execute(() -> {
            try {
                channel.writeAndFlush(packet);
                if (channel instanceof EmbeddedChannel e) {
                    e.outboundMessages().clear();
                }
            } catch (Throwable t) {
                Rzmc.logServer(3, "[NMS] packet send failed: " + t);
            }
            scheduleFlush();
        });
    }

    private static void scheduleFlush() {
        if (FLUSH_PENDING.compareAndSet(false, true)) {
            exec.execute(() -> {
                FLUSH_PENDING.set(false);
                flush();
            });
        }
    }

    private static void flush() {
        if (BATCH.isEmpty()) {
            return;
        }
        String[] all = BATCH.toArray(new String[0]);
        BATCH.clear();
        Ops.call("nms.batch", all);
    }

    private static synchronized void start() {
        if (exec != null) {
            return;
        }
        exec = new ScheduledThreadPoolExecutor(1, r -> {
            Thread t = new Thread(r, "rzmc-nms");
            t.setDaemon(true);
            execThread = t;
            return t;
        });
        exec.scheduleWithFixedDelay(() -> {
            try {
                pass();
            } catch (Throwable ignored) {
            }
        }, 200, 200, TimeUnit.MILLISECONDS);
    }

    private static void pass() {
        long[] raw = Natives.playerUuids();
        Set<UUID> online = new HashSet<>();
        for (int i = 0; i + 1 < raw.length; i += 2) {
            online.add(new UUID(raw[i], raw[i + 1]));
        }
        HANDLES.keySet().removeIf(id -> !online.contains(id));
        for (Handle h : HANDLES.values()) {
            List<String> names = h.channel.pipeline().names();
            if (!names.contains("TAB-TablistEntryTracker") && !names.contains("TAB")) {
                continue;
            }
            if (!names.equals(h.lastNames)) {
                h.lastNames = new ArrayList<>(names);
                h.mirrored.clear();
            }
            List<UUID> add = new ArrayList<>();
            for (UUID u : online) {
                if (!h.mirrored.contains(u)) {
                    add.add(u);
                }
            }
            List<UUID> remove = new ArrayList<>();
            for (UUID u : h.mirrored) {
                if (!online.contains(u)) {
                    remove.add(u);
                }
            }
            mirroring = true;
            try {
                if (!add.isEmpty()) {
                    List<ClientboundPlayerInfoUpdatePacket.Entry> entries = new ArrayList<>();
                    for (UUID u : add) {
                        String pn = Natives.playerName(u.getMostSignificantBits(), u.getLeastSignificantBits());
                        entries.add(new ClientboundPlayerInfoUpdatePacket.Entry(u, new com.mojang.authlib.GameProfile(u, pn == null ? "unknown" : pn, new com.mojang.authlib.properties.PropertyMap(com.google.common.collect.ImmutableMultimap.of())), true, 0, GameType.SURVIVAL, null, true, 0, null));
                    }
                    h.channel.writeAndFlush(new ClientboundPlayerInfoUpdatePacket(EnumSet.of(ClientboundPlayerInfoUpdatePacket.Action.ADD_PLAYER), entries));
                    h.mirrored.addAll(add);
                }
                if (!remove.isEmpty()) {
                    h.channel.writeAndFlush(new ClientboundPlayerInfoRemovePacket(remove));
                    h.mirrored.removeAll(remove);
                }
            } finally {
                mirroring = false;
            }
            h.channel.outboundMessages().clear();
        }
        scheduleFlush();
    }
}
