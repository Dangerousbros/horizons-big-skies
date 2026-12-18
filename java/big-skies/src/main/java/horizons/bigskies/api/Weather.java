package horizons.bigskies.api;

import java.util.List;

/**
 * The weather where the player is, as the mod has it, for the pack's other mods (horizon_sdk.rs {@code Weather}).
 *
 * @param windX the way the wind blows toward (x of a unit vector)
 * @param windZ the way the wind blows toward (z of a unit vector)
 * @param windSpeed its speed (m/s)
 * @param rain what falls here (0..1)
 * @param snow how much of it is snow (0..1)
 * @param storm the storm (0..1)
 * @param cover cloud cover overhead (0..1)
 * @param fog the valley fog's amount now (0..1)
 * @param seaFog the sea fog's amount now (0..1)
 * @param freezingLevel the freezing level (y)
 * @param thunder the thunder heard lately (the newest last)
 * @param seconds the weather's real seconds
 */
public record Weather(float windX, float windZ, float windSpeed, float rain, float snow, float storm, float cover,
        float fog, float seaFog, float freezingLevel, List<Heard> thunder, double seconds) {}
