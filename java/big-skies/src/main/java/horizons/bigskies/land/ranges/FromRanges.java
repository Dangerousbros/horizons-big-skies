package horizons.bigskies.land.ranges;

import horizons.bigskies.land.LandHere;
import java.util.Optional;
import horizons.ranges.api.Ranges;
import horizons.ranges.api.Senses;

/** The bridge to Ranges' API. Loaded only when Ranges is installed ({@link horizons.bigskies.land.Land}). */
public final class FromRanges {
    private FromRanges() {}

    public static Optional<LandHere> here(double x, double z) {
        return Ranges.api().senses(x, z).map(FromRanges::of);
    }

    public static void readBuilt(long seed, int x, int z, Runnable read) {
        Ranges.api().readBuilt(seed, x, z, read);
    }

    static LandHere of(Senses s) {
        return new LandHere(s.x(), s.z(), s.ground(), s.temperature(), s.wetness(), s.aridity(), s.snowLine(), s.ice(),
                s.onIce(), s.exposure(), s.trough(), s.toSea(), s.cliffs(), s.still());
    }
}
