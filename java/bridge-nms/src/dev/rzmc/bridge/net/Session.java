package dev.rzmc.bridge.net;

import com.mojang.authlib.GameProfile;
import dev.rzmc.bridge.nms.VanillaBoot;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import io.netty.channel.ChannelFuture;
import io.netty.channel.ChannelInboundHandlerAdapter;
import io.netty.channel.ChannelOutboundHandlerAdapter;
import io.netty.channel.ChannelPipeline;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import net.minecraft.network.Connection;
import net.minecraft.server.level.ServerPlayer;
import org.bukkit.craftbukkit.entity.CraftPlayer;

final class Session {
    static final int LOGIN = 2;
    static final int CONFIGURATION = 4;

    final long id;
    final RzmcChannel channel;
    final RzmcConnection connection;
    volatile int state;
    volatile UUID uuid;
    volatile String name = "";
    volatile int entityId;
    volatile CraftPlayer bukkit;
    boolean failed;
    private boolean closedByServer;
    private List<byte[]> outbound;
    private List<byte[]> inbound;
    private ServerPlayer handle;

    Session(long id, InetSocketAddress local, InetSocketAddress remote) throws ReflectiveOperationException {
        this.id = id;
        this.channel = new RzmcChannel(local, remote, this::sent, this::closed);
        this.connection = new RzmcConnection(this);
        VanillaBoot.set(Connection.class, connection, "channel", channel);
        VanillaBoot.set(Connection.class, connection, "address", remote);
        ChannelPipeline pipeline = channel.pipeline();
        pipeline.addLast("splitter", new ChannelInboundHandlerAdapter());
        pipeline.addLast("decoder", new ChannelInboundHandlerAdapter());
        pipeline.addLast("bundler", new ChannelInboundHandlerAdapter());
        pipeline.addLast("prepender", new ChannelOutboundHandlerAdapter());
        pipeline.addLast("encoder", new PacketEncoder(this));
        pipeline.addLast("unbundler", new ChannelOutboundHandlerAdapter());
        pipeline.addLast("packet_handler", connection);
    }

    private void sent(byte[] packet) {
        List<byte[]> capture = outbound;
        if (capture != null) {
            capture.add(packet);
        } else {
            RzmcNet.push(RzmcNet.OUT_INJECT, id, 0, packet);
        }
    }

    void received(byte[] packet) {
        List<byte[]> capture = inbound;
        if (capture != null) {
            capture.add(packet);
        } else {
            RzmcNet.push(RzmcNet.IN_INJECT, id, 0, packet);
        }
    }

    private void closed() {
        if (!closedByServer) {
            RzmcNet.push(RzmcNet.CLOSE_REQ, id, 0, "{\"translate\":\"multiplayer.disconnect.generic\"}".getBytes(StandardCharsets.UTF_8));
        }
    }

    void close() {
        closedByServer = true;
        channel.close();
    }

    private static ByteBuf buffer(byte[] data) {
        return Unpooled.buffer(data.length + 16).writeBytes(data);
    }

    void out(int seq, byte[] data) {
        if (state == LOGIN) {
            loginSuccess(data);
        }
        List<byte[]> result = new ArrayList<>(1);
        boolean pass = !channel.isOpen();
        if (!pass) {
            failed = false;
            outbound = result;
            try {
                ChannelFuture future = channel.writeAndFlush(buffer(data));
                channel.flush();
                pass = result.isEmpty() && (failed || future.isDone() && !future.isSuccess());
                if (future.cause() != null) {
                    RzmcNet.warn("An outbound packet handler failed: " + future.cause());
                }
            } catch (Throwable t) {
                pass = true;
                RzmcNet.warn("An outbound packet handler failed: " + t);
            } finally {
                outbound = null;
            }
        }
        RzmcNet.result(RzmcNet.OUT_RESULT, id, seq, pass ? List.of(data) : result);
    }

    void in(int seq, byte[] data) {
        List<byte[]> result = new ArrayList<>(1);
        boolean pass = !channel.isOpen();
        if (!pass) {
            failed = false;
            inbound = result;
            try {
                channel.pipeline().fireChannelRead(buffer(data));
                channel.pipeline().fireChannelReadComplete();
                channel.flush();
                pass = result.isEmpty() && failed;
            } catch (Throwable t) {
                pass = true;
                RzmcNet.warn("An inbound packet handler failed: " + t);
            } finally {
                inbound = null;
            }
        }
        RzmcNet.result(RzmcNet.IN_RESULT, id, seq, pass ? List.of(data) : result);
    }

    private void loginSuccess(byte[] data) {
        if (data.length < 18 || data[0] != 2) {
            return;
        }
        ByteBuf in = Unpooled.wrappedBuffer(data, 1, data.length - 1);
        UUID profile = new UUID(in.readLong(), in.readLong());
        int length = in.readByte() & 0x7f;
        if (length <= in.readableBytes()) {
            name = in.readCharSequence(length, StandardCharsets.UTF_8).toString();
        }
        identify(profile);
    }

    void identify(UUID profile) {
        uuid = profile;
        RzmcNet.index(profile, this);
    }

    synchronized ServerPlayer handle(CraftPlayer player) {
        bukkit = player;
        if (handle == null) {
            try {
                handle = VanillaBoot.player(connection, new GameProfile(uuid, player.getName()), entityId == 0 ? player.getEntityId() : entityId);
            } catch (ReflectiveOperationException e) {
                throw new IllegalStateException(e);
            }
        }
        return handle;
    }
}
