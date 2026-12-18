package horizons.ranges.mc;

import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.fabric.api.networking.v1.PayloadTypeRegistry;
import net.fabricmc.fabric.api.networking.v1.ServerPlayConnectionEvents;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.ByteBufCodecs;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import horizons.ranges.api.MapRanges;

/**
 * {@code ranges:hello} (Q3; Rust's payload of the same name and glue.rs {@code client_seed}): as a player joins, the
 * server tells the client its overworld's seed and whether Ranges generates it. The client then reads the map's senses
 * itself ({@code MapRanges.start}), building no tile. Without the payload (a server without Ranges) the client stays
 * on the stub: Ranges' senses off, {@code RangesApi.seed()} empty.
 */
public record Hello(long seed, boolean ranges) implements CustomPacketPayload {
    public static final Type<Hello> TYPE = new Type<>(Identifier.fromNamespaceAndPath(RangesMod.ID, "hello"));
    public static final StreamCodec<RegistryFriendlyByteBuf, Hello> CODEC = StreamCodec.composite(
            ByteBufCodecs.LONG, Hello::seed, ByteBufCodecs.BOOL, Hello::ranges, Hello::new);

    @Override
    public Type<Hello> type() {
        return TYPE;
    }

    /** What the server's overworld is (null: no overworld). */
    static Hello of(MinecraftServer server) {
        ServerLevel overworld = server.overworld();
        if (overworld == null) return null;
        return new Hello(overworld.getSeed(), overworld.getChunkSource().getGenerator() instanceof RangesChunkGenerator);
    }

    static void register() {
        PayloadTypeRegistry.clientboundPlay().register(TYPE, CODEC);
        ServerPlayConnectionEvents.JOIN.register((handler, sender, server) -> {
            Hello h = of(server);
            if (h != null) sender.sendPacket(h);
        });
        // (the server's own reads, readBuilt: its Ranges world is known)
        ServerLifecycleEvents.SERVER_STARTED.register(server -> {
            Hello h = of(server);
            if (h != null && h.ranges()) MapRanges.knowWorld(h.seed());
        });
    }
}
