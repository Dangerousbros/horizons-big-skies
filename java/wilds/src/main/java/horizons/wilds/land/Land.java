package horizons.wilds.land;

import java.util.Optional;

/**
 * What Ranges' map says round the player, when Ranges is installed and this is a Continents world; else empty, and
 * Wilds reads the blocks round the player instead (as without Ranges on Horizon). This class never names a Ranges
 * class; {@link horizons.wilds.land.ranges.FromRanges} does, and it is loaded only when Ranges is.
 */
public final class Land {
    private Land() {}

    /** "ranges" or "none". */
    public static String source() {
        return Pack.RANGES ? "ranges" : "none";
    }

    public static Optional<Shore> here(double x, double z) {
        return Pack.RANGES ? horizons.wilds.land.ranges.FromRanges.here(x, z) : Optional.empty();
    }

    /**
     * Everything lib.rs {@code read_land} reads of the map round x z (the newest answer: the same object while Ranges
     * hasn't answered anew, so a caller can tell a new answer by identity), or empty.
     */
    public static Optional<Senses> senses(double x, double z) {
        return Pack.RANGES ? horizons.wilds.land.ranges.FromRanges.senses(x, z) : Optional.empty();
    }

    /** A block property of the client's world (as Horizon's {@code Host::block_property}), for the geysers' watch. */
    @FunctionalInterface
    public interface BlockProperty {
        Optional<String> at(int x, int y, int z, String property);
    }

    /** How hard the geyser {@code vent} plays now (Ranges' {@code geyser}: 0 between eruptions, 1 erupting); 0 without Ranges. */
    public static float geyser(Senses.Vent vent, double seconds, BlockProperty blocks) {
        return Pack.RANGES && vent.handle() != null ? horizons.wilds.land.ranges.FromRanges.geyser(vent, seconds, blocks) : 0.0f;
    }
}
