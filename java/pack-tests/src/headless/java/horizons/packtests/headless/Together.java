package horizons.packtests.headless;

import static horizons.packtests.headless.Degraded.expect;

import java.util.List;
import java.util.Optional;
import horizons.ranges.api.Hot;
import horizons.ranges.api.Ranges;
import horizons.ranges.api.Vent;

/** All three: the bridges link against the real API classes and, through the stubs, answer empty. */
final class Together {
    static void run(List<String> fails) {
        expect(fails, "big_skies bridge to Ranges", horizons.bigskies.land.ranges.FromRanges.here(100, 200).isPresent(), false);
        expect(fails, "wilds bridge to Ranges", horizons.wilds.land.ranges.FromRanges.here(100, 200).isPresent(), false);
        expect(fails, "wilds bridge to Big Skies", horizons.wilds.land.skies.FromSkies.wind().isPresent(), false);
        Hot steady = new Hot(0, 64, 0, Vent.GEYSER, 3, 0, true);
        expect(fails, "Ranges stub: a steady geyser plays",
                Ranges.api().geyser((x, y, z, p) -> Optional.empty(), steady, 10.0), 1.0f);
        boolean[] ran = {false};
        boolean read = Ranges.api().readBuilt(1L, 0, 0, () -> ran[0] = true);
        expect(fails, "Ranges stub: readBuilt runs the read, off a Continents world", !read && ran[0], true);
        expect(fails, "Ranges stub: no seed", Ranges.api().seed().isPresent(), false);
    }
}
