package horizons.ranges.mc.dh;

import com.seibel.distanthorizons.api.DhApi;
import com.seibel.distanthorizons.api.interfaces.world.IDhApiLevelWrapper;
import com.seibel.distanthorizons.api.methods.events.abstractEvents.DhApiLevelLoadEvent;
import com.seibel.distanthorizons.api.methods.events.sharedParameterObjects.DhApiEventParam;
import horizons.ranges.mc.RangesChunkGenerator;
import horizons.ranges.mc.RangesConfig;
import horizons.ranges.mc.RangesMod;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.Level;

/**
 * Distant Horizons (Q8): when DH is installed, each Ranges overworld it loads gets {@link RangesDistantGenerator},
 * which draws DH's far terrain straight from Ranges' map. Only {@link RangesMod} names this class, and only when the
 * {@code distanthorizons} mod is loaded, so Ranges runs without DH (its API is compile-only). With
 * {@code distant-horizons=full} in config/ranges.properties nothing is registered, and DH runs Ranges' own chunk
 * generator for its far terrain (exact, and much slower).
 */
public final class DistantHorizons {
    private DistantHorizons() {}

    /** Levels Ranges' far terrain generator was registered for; far chunks it made, and their time (ns). */
    public static final java.util.concurrent.atomic.AtomicInteger REGISTERED = new java.util.concurrent.atomic.AtomicInteger();
    public static final java.util.concurrent.atomic.AtomicLong CHUNKS = new java.util.concurrent.atomic.AtomicLong(),
            NANOS = new java.util.concurrent.atomic.AtomicLong();
    /** Data sources made, by DH detail level (a column 2^level blocks wide). */
    public static final java.util.concurrent.atomic.AtomicLongArray LEVELS = new java.util.concurrent.atomic.AtomicLongArray(16);

    public static void register() {
        if (!RangesConfig.distantFromMap()) {
            RangesMod.LOG.info("[mod ranges] Distant Horizons: far terrain from Ranges' own generator (distant-horizons=full)");
            return;
        }
        DhApi.events.bind(DhApiLevelLoadEvent.class, new DhApiLevelLoadEvent() {
            @Override
            public void onLevelLoad(DhApiEventParam<EventParam> input) {
                levelLoaded(input.value.levelWrapper);
            }
        });
        RangesMod.LOG.info("[mod ranges] Distant Horizons: far terrain from Ranges' map");
    }

    static void levelLoaded(IDhApiLevelWrapper wrapper) {
        // a server level of a Ranges world's overworld (singleplayer and a server both have one; a client of a
        // remote server has only its client level, and DH asks that server for its far terrain)
        if (!(wrapper.getWrappedMcObject() instanceof ServerLevel level) || level.dimension() != Level.OVERWORLD) return;
        if (!(level.getChunkSource().getGenerator() instanceof RangesChunkGenerator generator)) return;
        var result = DhApi.worldGenOverrides.registerWorldGeneratorOverride(wrapper, new RangesDistantGenerator(level, generator, wrapper));
        if (result.success) {
            REGISTERED.incrementAndGet();
            RangesMod.LOG.info("[mod ranges] Distant Horizons: far terrain generator registered for {}", level.dimension());
        } else RangesMod.LOG.warn("[mod ranges] Distant Horizons: the far terrain generator was refused: {}", result.message);
    }
}
