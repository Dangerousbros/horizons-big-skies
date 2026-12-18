package horizons.ranges.api;

import java.util.Optional;
import java.util.OptionalLong;

/**
 * The stand-in until the senses are ported: it answers as Ranges does off a Continents world (nothing known), so the
 * other mods take their degraded path. Steady geysers still play, as in Rust.
 */
public final class StubRanges implements RangesApi {
    @Override
    public OptionalLong seed() {
        return OptionalLong.empty();
    }

    @Override
    public Optional<Senses> senses(double x, double z) {
        return Optional.empty();
    }

    @Override
    public Optional<Cells> cells(int key, Grid grid) {
        return Optional.empty();
    }

    @Override
    public float geyser(BlockProperty blocks, Hot vent, double seconds) {
        return vent.steady() ? 1.0f : 0.0f;
    }

    @Override
    public boolean readBuilt(long seed, int x, int z, Runnable read) {
        read.run();
        return false;
    }
}
