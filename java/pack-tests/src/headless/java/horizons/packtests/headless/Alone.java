package horizons.packtests.headless;

import static horizons.packtests.headless.Degraded.expect;

import java.util.List;

/** Big Skies and Wilds without Ranges: they answer "none" and empty. Names no Ranges class. */
final class Alone {
    static void run(List<String> fails) {
        expect(fails, "big_skies Land.source", horizons.bigskies.land.Land.source(), "none");
        expect(fails, "big_skies Land.here", horizons.bigskies.land.Land.here(100, 200).isPresent(), false);
        expect(fails, "wilds Land.source", horizons.wilds.land.Land.source(), "none");
        expect(fails, "wilds Land.here", horizons.wilds.land.Land.here(100, 200).isPresent(), false);
        // Big Skies is on this classpath, but no loader says it is loaded: empty, nothing of it linked
        expect(fails, "wilds Sky.wind", horizons.wilds.land.Sky.wind().isPresent(), false);
    }
}
