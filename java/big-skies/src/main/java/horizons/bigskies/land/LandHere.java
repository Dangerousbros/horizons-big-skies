package horizons.bigskies.land;

/**
 * The place round the player as the sky uses it (horizon_sdk.rs {@code LandHere}): ground, the air at sea level and
 * the land's wetness, aridity (over 0 in the arid country), snow line, glacier ice round about (0..1) and underfoot, how
 * exposed it stands (0 hollow .. 1 crest), a glacial trough's floor (0..1), the sea (blocks), the coast's cliffs
 * (0..1), still water (0..1). Big Skies' own type, so that nothing outside {@code horizons.bigskies.land.ranges} names Ranges'
 * classes.
 */
public record LandHere(double x, double z, float ground, float temperature, float wetness, float aridity,
        float snowLine, float ice, boolean onIce, float exposure, float trough, float toSea, float cliffs,
        float still) {}
