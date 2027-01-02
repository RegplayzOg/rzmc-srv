package dev.rzmc.bridge.net;

import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.channel.ChannelHandlerContext;
import io.netty.util.ReferenceCountUtil;
import net.minecraft.network.Connection;
import net.minecraft.network.protocol.PacketFlow;

final class RzmcConnection extends Connection {
    final Session session;

    RzmcConnection(Session session) {
        super(PacketFlow.SERVERBOUND);
        this.session = session;
    }

    @Override
    public void channelActive(ChannelHandlerContext context) {
        context.fireChannelActive();
    }

    @Override
    public void channelInactive(ChannelHandlerContext context) {
        context.fireChannelInactive();
    }

    @Override
    public void channelRead(ChannelHandlerContext context, Object message) {
        try {
            if (message instanceof ByteBuf bytes) {
                if (bytes.isReadable()) {
                    session.received(ByteBufUtil.getBytes(bytes));
                }
            } else {
                RzmcNet.warn("Dropped an inbound message of type " + message.getClass().getName());
            }
        } finally {
            ReferenceCountUtil.release(message);
        }
    }

    @Override
    public void exceptionCaught(ChannelHandlerContext context, Throwable cause) {
        session.failed = true;
        RzmcNet.warn("A packet handler failed: " + cause);
    }
}
