package dev.rzmc.bridge.net;

import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.channel.AbstractChannel;
import io.netty.channel.ChannelConfig;
import io.netty.channel.ChannelMetadata;
import io.netty.channel.ChannelOutboundBuffer;
import io.netty.channel.ChannelPromise;
import io.netty.channel.DefaultChannelConfig;
import io.netty.channel.EventLoop;
import java.net.SocketAddress;
import java.util.function.Consumer;

public final class RzmcChannel extends AbstractChannel {
    private static final ChannelMetadata METADATA = new ChannelMetadata(false);
    private final ChannelConfig config;
    private final SocketAddress local;
    private final SocketAddress remote;
    private final Consumer<byte[]> wire;
    private final Runnable onClose;
    private volatile boolean open = true;

    RzmcChannel(SocketAddress local, SocketAddress remote, Consumer<byte[]> wire, Runnable onClose) {
        super(null);
        this.config = new DefaultChannelConfig(this);
        this.local = local;
        this.remote = remote;
        this.wire = wire;
        this.onClose = onClose;
    }

    @Override
    protected AbstractUnsafe newUnsafe() {
        return new AbstractUnsafe() {
            @Override
            public void connect(SocketAddress remoteAddress, SocketAddress localAddress, ChannelPromise promise) {
                promise.setFailure(new UnsupportedOperationException());
            }
        };
    }

    @Override
    protected boolean isCompatible(EventLoop loop) {
        return true;
    }

    @Override
    protected SocketAddress localAddress0() {
        return local;
    }

    @Override
    protected SocketAddress remoteAddress0() {
        return remote;
    }

    @Override
    protected void doBind(SocketAddress localAddress) {
    }

    @Override
    protected void doDisconnect() {
        doClose();
    }

    @Override
    protected void doClose() {
        if (!open) {
            return;
        }
        open = false;
        onClose.run();
    }

    @Override
    protected void doBeginRead() {
    }

    @Override
    protected void doWrite(ChannelOutboundBuffer buffer) {
        Object message;
        while ((message = buffer.current()) != null) {
            if (message instanceof ByteBuf bytes) {
                if (bytes.isReadable() && wire != null) {
                    wire.accept(ByteBufUtil.getBytes(bytes));
                }
            } else {
                RzmcNet.warn("Dropped an outbound message of type " + message.getClass().getName());
            }
            buffer.remove();
        }
    }

    @Override
    public ChannelConfig config() {
        return config;
    }

    @Override
    public boolean isOpen() {
        return open;
    }

    @Override
    public boolean isActive() {
        return open;
    }

    @Override
    public ChannelMetadata metadata() {
        return METADATA;
    }
}
