package horizons.bigskies.land;

import java.util.Optional;
import net.fabricmc.loader.api.FabricLoader;

/**
 * The land under the sky, from Ranges when it is installed (skies/mod/src/land.rs reads it), else nothing: the sky
 * then keeps the biomes' climate. This class never names a Ranges class; {@link horizons.bigskies.land.ranges.FromRanges}
 * does, and it is loaded only when Ranges is.
 */
public final class Land {
    private static final boolean RANGES = present("ranges");

    private Land() {}

    static boolean present(String mod) {
        try {
            return FabricLoader.getInstance().isModLoaded(mod);
        } catch (Throwable t) {
            return false; // no loader (a headless check): as if absent
        }
    }

    /** Where the land comes from: "ranges" or "none". */
    public static String source() {
        return RANGES ? "ranges" : "none";
    }

    /**
     * For the server half's climate read: runs {@code read} at column x z of the world of {@code seed}, where Ranges'
     * map round it is built (a Continents world) or as it is (any other world, or no Ranges). True if it ran.
     * (glue.rs {@code READ_BUILT}: a new world's first climate read must build none of Ranges' tiles on the server
     * thread.)
     */
    public static boolean readBuilt(long seed, int x, int z, Runnable read) {
        if (!RANGES) {
            read.run();
            return true;
        }
        boolean[] ran = {false};
        horizons.bigskies.land.ranges.FromRanges.readBuilt(seed, x, z, () -> {
            ran[0] = true;
            read.run();
        });
        return ran[0];
    }

    /** The place round x z as Ranges' map says, or empty (no Ranges, not a Continents world, or not read yet). */
    public static Optional<LandHere> here(double x, double z) {
        return RANGES ? horizons.bigskies.land.ranges.FromRanges.here(x, z) : Optional.empty();
    }
}
