package horizons.bigskies.net;

import net.fabricmc.fabric.api.networking.v1.PayloadTypeRegistry;
import net.minecraft.network.codec.ByteBufCodecs;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;

/**
 * The channels between Big Skies' halves (glue.rs {@code WORK}, {@code ANSWER}): each carries one message of the byte
 * wire ({@link horizons.bigskies.world.Wire}). Work goes from the window to the server half, in batches (kind 9);
 * answers come back.
 */
public final class SkiesNet {
    private SkiesNet() {}

    public record Work(byte[] data) implements CustomPacketPayload {
        public static final Type<Work> TYPE = new Type<>(Identifier.fromNamespaceAndPath("big_skies", "work"));
        public static final StreamCodec<io.netty.buffer.ByteBuf, Work> CODEC = ByteBufCodecs.BYTE_ARRAY.map(Work::new, Work::data);

        @Override
        public Type<Work> type() {
            return TYPE;
        }
    }

    public record Answer(byte[] data) implements CustomPacketPayload {
        public static final Type<Answer> TYPE = new Type<>(Identifier.fromNamespaceAndPath("big_skies", "answer"));
        public static final StreamCodec<io.netty.buffer.ByteBuf, Answer> CODEC = ByteBufCodecs.BYTE_ARRAY.map(Answer::new, Answer::data);

        @Override
        public Type<Answer> type() {
            return TYPE;
        }
    }

    /** Both channels, on both sides (at start, from the main entrypoint). */
    public static void register() {
        PayloadTypeRegistry.serverboundPlay().register(Work.TYPE, Work.CODEC);
        PayloadTypeRegistry.clientboundPlay().register(Answer.TYPE, Answer.CODEC);
    }
}
