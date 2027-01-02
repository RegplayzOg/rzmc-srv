package dev.rzmc.bridge.net;

import dev.rzmc.bridge.nms.VanillaBoot;
import io.netty.buffer.ByteBuf;
import io.netty.channel.ChannelHandlerContext;
import io.netty.channel.ChannelOutboundHandlerAdapter;
import io.netty.channel.ChannelPromise;
import net.minecraft.network.ProtocolInfo;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.BundlePacket;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.configuration.ConfigurationProtocols;
import net.minecraft.network.protocol.game.GameProtocols;

final class PacketEncoder extends ChannelOutboundHandlerAdapter {
    private static volatile ProtocolInfo<?> play;
    private final Session session;

    PacketEncoder(Session session) {
        this.session = session;
    }

    @Override
    public void write(ChannelHandlerContext context, Object message, ChannelPromise promise) {
        if (!(message instanceof Packet<?> packet)) {
            context.write(message, promise);
            return;
        }
        if (packet instanceof BundlePacket<?> bundle) {
            for (Packet<?> part : bundle.subPackets()) {
                write(context, part, context.newPromise());
            }
            promise.setSuccess();
            return;
        }
        ByteBuf out = context.alloc().buffer();
        try {
            encode(out, packet);
        } catch (Throwable t) {
            out.release();
            RzmcNet.warn("Could not encode " + packet.type() + ": " + t);
            promise.setFailure(t);
            return;
        }
        context.write(out, promise);
    }

    @SuppressWarnings("unchecked")
    private void encode(ByteBuf out, Packet<?> packet) {
        ((StreamCodec<ByteBuf, Packet<?>>) (Object) protocol().codec()).encode(out, packet);
    }

    private ProtocolInfo<?> protocol() {
        if (session.state == Session.CONFIGURATION) {
            return ConfigurationProtocols.CLIENTBOUND;
        }
        ProtocolInfo<?> info = play;
        if (info == null) {
            info = GameProtocols.CLIENTBOUND_TEMPLATE.bind(RegistryFriendlyByteBuf.decorator(VanillaBoot.server().registryAccess()));
            play = info;
        }
        return info;
    }
}
