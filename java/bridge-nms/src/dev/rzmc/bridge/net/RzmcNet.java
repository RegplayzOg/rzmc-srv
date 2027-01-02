package dev.rzmc.bridge.net;

import dev.rzmc.bridge.Natives;
import dev.rzmc.bridge.Rzmc;
import io.netty.channel.Channel;
import io.netty.channel.ChannelFuture;
import io.netty.channel.ChannelFutureListener;
import io.netty.channel.ChannelHandlerContext;
import io.netty.channel.ChannelInboundHandlerAdapter;
import io.netty.channel.DefaultEventLoop;
import io.netty.channel.EventLoop;
import io.netty.util.concurrent.DefaultThreadFactory;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import net.minecraft.network.Connection;
import net.minecraft.network.PacketListener;
import net.minecraft.network.ProtocolInfo;
import net.minecraft.network.protocol.Packet;
import net.minecraft.server.level.ServerPlayer;
import org.bukkit.craftbukkit.entity.CraftPlayer;

public final class RzmcNet {
    private static final int OPEN = 1;
    private static final int STATE = 2;
    private static final int PLAYER = 3;
    private static final int OUT = 4;
    private static final int IN = 5;
    private static final int CLOSE = 6;
    static final int OUT_RESULT = 16;
    static final int IN_RESULT = 17;
    static final int OUT_INJECT = 18;
    static final int IN_INJECT = 19;
    static final int CLOSE_REQ = 20;
    private static final int NET_WANTS = 21;
    private static final int HEADER = 18;

    private static final Map<Long, Session> SESSIONS = new ConcurrentHashMap<>();
    private static final Map<UUID, Session> PLAYERS = new ConcurrentHashMap<>();
    private static final Set<String> WARNED = ConcurrentHashMap.newKeySet();
    private static final InetSocketAddress LOCAL = new InetSocketAddress(InetAddress.getLoopbackAddress(), 25565);
    private static EventLoop loop;
    private static Channel server;
    private static List<Connection> connections;

    private RzmcNet() {
    }

    public static synchronized ChannelFuture boot(List<Connection> serverConnections) throws InterruptedException {
        connections = serverConnections;
        loop = new DefaultEventLoop(new DefaultThreadFactory("rzmc-net", true));
        server = new RzmcChannel(LOCAL, null, null, () -> {
        });
        loop.register(server).sync();
        server.eventLoop().submit(() -> server.pipeline().addLast("rzmc_accept", new ChannelInboundHandlerAdapter() {
            @Override
            public void channelRead(ChannelHandlerContext context, Object message) {
                if (message instanceof Channel child) {
                    loop.register(child);
                }
            }
        })).sync();
        loop.scheduleAtFixedRate(RzmcNet::flush, 50, 50, TimeUnit.MILLISECONDS);
        Thread poller = new Thread(RzmcNet::poll, "rzmc-net-poll");
        poller.setDaemon(true);
        poller.start();
        return server.newSucceededFuture();
    }

    public static ServerPlayer player(CraftPlayer player) {
        Session session = PLAYERS.get(player.getUniqueId());
        return session == null ? null : session.handle(player);
    }

    public static CraftPlayer bukkit(Object entity) {
        if (entity instanceof ServerPlayer player && player.connection != null) {
            Session session = PLAYERS.get(player.getUUID());
            return session == null ? null : session.bukkit;
        }
        return null;
    }

    public static boolean channelRead(Connection connection, ChannelHandlerContext context, Packet<?> packet) {
        return false;
    }

    public static boolean send(Connection connection, Packet<?> packet, ChannelFutureListener listener, boolean flush) {
        if (!(connection instanceof RzmcConnection own)) {
            return false;
        }
        Channel channel = own.session.channel;
        ChannelFuture future = flush ? channel.writeAndFlush(packet) : channel.write(packet);
        if (listener != null) {
            future.addListener(listener);
        }
        return true;
    }

    public static boolean inboundProtocol(Connection connection, ProtocolInfo<?> protocol, PacketListener listener) {
        return false;
    }

    public static boolean outboundProtocol(Connection connection, ProtocolInfo<?> protocol) {
        return false;
    }

    static void index(UUID uuid, Session session) {
        PLAYERS.put(uuid, session);
    }

    static void warn(String message) {
        if (WARNED.size() < 64 && WARNED.add(message)) {
            Rzmc.logServer(3, message);
        }
    }

    private static void flush() {
        for (Session session : SESSIONS.values()) {
            session.channel.flush();
        }
    }

    private static void poll() {
        ByteBuffer buffer = direct(1 << 20);
        boolean announced = false;
        while (true) {
            try {
                int read = Natives.netPoll(buffer, 200);
                if (read == -1) {
                    if (announced) {
                        announced = false;
                        loop.execute(RzmcNet::closeAll);
                    }
                    Thread.sleep(100);
                    continue;
                }
                if (!announced) {
                    push(NET_WANTS, -1L, 0, new byte[] {1});
                    announced = true;
                }
                if (read < -1) {
                    buffer = direct(-read);
                    continue;
                }
                int offset = 0;
                while (offset + HEADER <= read) {
                    int kind = buffer.get(offset);
                    long id = buffer.getLong(offset + 1);
                    int seq = buffer.getInt(offset + 9);
                    int state = buffer.get(offset + 13);
                    byte[] data = new byte[buffer.getInt(offset + 14)];
                    buffer.get(offset + HEADER, data);
                    offset += HEADER + data.length;
                    loop.execute(() -> handle(kind, id, seq, state, data));
                }
            } catch (InterruptedException e) {
                return;
            } catch (Throwable t) {
                warn("The packet queue reader failed: " + t);
            }
        }
    }

    private static void handle(int kind, long id, int seq, int state, byte[] data) {
        try {
            if (kind == OPEN) {
                open(id, data);
                return;
            }
            Session session = SESSIONS.get(id);
            if (session == null) {
                pass(kind, id, seq, data);
                return;
            }
            session.state = state;
            switch (kind) {
                case STATE -> {
                }
                case PLAYER -> player(session, data);
                case OUT -> session.out(seq, data);
                case IN -> session.in(seq, data);
                case CLOSE -> close(session);
                default -> warn("Unknown packet record " + kind);
            }
        } catch (Throwable t) {
            warn("Packet record " + kind + " failed: " + t);
            pass(kind, id, seq, data);
        }
    }

    private static void pass(int kind, long id, int seq, byte[] data) {
        if (kind == OUT || kind == IN) {
            result(kind == OUT ? OUT_RESULT : IN_RESULT, id, seq, List.of(data));
        }
    }

    private static void open(long id, byte[] data) throws Exception {
        ByteBuffer in = ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN);
        int port = in.getShort(4) & 0xffff;
        String ip = new String(data, 6, data.length - 6, StandardCharsets.UTF_8);
        Session session = new Session(id, LOCAL, new InetSocketAddress(InetAddress.getByName(ip), port));
        SESSIONS.put(id, session);
        synchronized (connections) {
            connections.add(session.connection);
        }
        server.pipeline().fireChannelRead(session.channel);
    }

    private static void player(Session session, byte[] data) {
        ByteBuffer in = ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN);
        UUID uuid = new UUID(in.getLong(), in.getLong());
        session.entityId = in.getInt();
        session.name = new String(data, 20, data.length - 20, StandardCharsets.UTF_8);
        session.identify(uuid);
    }

    private static void close(Session session) {
        SESSIONS.remove(session.id);
        if (session.uuid != null) {
            PLAYERS.remove(session.uuid, session);
        }
        synchronized (connections) {
            connections.remove(session.connection);
        }
        session.close();
    }

    private static void closeAll() {
        for (Session session : List.copyOf(SESSIONS.values())) {
            close(session);
        }
    }

    private static ByteBuffer direct(int size) {
        return ByteBuffer.allocateDirect(size).order(ByteOrder.LITTLE_ENDIAN);
    }

    static void result(int kind, long id, int seq, List<byte[]> items) {
        int size = 0;
        for (byte[] item : items) {
            size += 4 + item.length;
        }
        ByteBuffer out = record(kind, id, seq, size);
        for (byte[] item : items) {
            out.putInt(item.length).put(item);
        }
        Natives.netPush(out, out.position());
    }

    static void push(int kind, long id, int seq, byte[] data) {
        ByteBuffer out = record(kind, id, seq, data.length);
        out.put(data);
        Natives.netPush(out, out.position());
    }

    private static ByteBuffer record(int kind, long id, int seq, int length) {
        ByteBuffer out = direct(HEADER + length);
        out.put((byte) kind).putLong(id).putInt(seq).put((byte) 0).putInt(length);
        return out;
    }
}
