package horizons.wilds.land;

import java.util.List;
import java.util.Optional;

/**
 * Big Skies' weather for Wilds (lib.rs {@code read_sky}, and the sky's wind for the plants, motes and wind sound: env.rs
 * {@code sky_wind}), when Big Skies is installed and drawing; else empty, and Wilds keeps the game's own weather and
 * its own wind. This class never names a Big Skies class; {@link horizons.wilds.land.skies.FromSkies} does.
 */
public final class Sky {
    private Sky() {}

    /** "big_skies" or "none". */
    public static String source() {
        return Pack.SKIES ? "big_skies" : "none";
    }

    /** The sky's wind here, or empty (no Big Skies, or the sky off). */
    public static Optional<SkyWind> wind() {
        return Pack.SKIES ? horizons.wilds.land.skies.FromSkies.wind() : Optional.empty();
    }

    /** The sky's weather here, or empty (no Big Skies, or the sky off). */
    public static Optional<Weather> weather() {
        return Pack.SKIES ? horizons.wilds.land.skies.FromSkies.weather() : Optional.empty();
    }

    /** The wind toward x z (a unit vector) at a speed (m/s), and the rain and storm (0..1). */
    public record SkyWind(float towardX, float towardZ, float speed, float rain, float storm) {}

    /**
     * Big Skies' weather (its {@code Weather}): the wind toward x z and its speed (m/s); what falls (0..1), how much of
     * it is snow, the storm, the cloud cover, the valley fog and the sea fog round the player (0..1); the thunder heard
     * lately (the newest last); and the weather's own seconds, which the thunder's times count.
     */
    public record Weather(float windX, float windZ, float windSpeed, float rain, float snow, float storm, float cover,
            float fog, float seaFog, List<Thunder> thunder, double seconds) {}

    /** A thunderclap heard: how far its strike was (m), how loud (0..1), and when (the weather's seconds). */
    public record Thunder(float distance, float loudness, double at) {}
}
