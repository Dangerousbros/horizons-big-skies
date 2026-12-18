package horizons.wilds.land.skies;

import horizons.bigskies.api.BigSkies;
import horizons.bigskies.api.Heard;
import horizons.wilds.land.Sky;
import horizons.wilds.land.Sky.SkyWind;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;

/** The bridge to Big Skies' API. Loaded only when Big Skies is installed ({@link horizons.wilds.land.Sky}). */
public final class FromSkies {
    private FromSkies() {}

    public static Optional<SkyWind> wind() {
        return BigSkies.api().weather().map(w -> new SkyWind(w.windX(), w.windZ(), w.windSpeed(), w.rain(), w.storm()));
    }

    public static Optional<Sky.Weather> weather() {
        return BigSkies.api().weather().map(w -> {
            List<Sky.Thunder> thunder = new ArrayList<>();
            if (w.thunder() != null) {
                for (Heard h : w.thunder()) {
                    thunder.add(new Sky.Thunder(h.distance(), h.loudness(), h.at()));
                }
            }
            return new Sky.Weather(w.windX(), w.windZ(), w.windSpeed(), w.rain(), w.snow(), w.storm(), w.cover(), w.fog(),
                    w.seaFog(), thunder, w.seconds());
        });
    }
}
