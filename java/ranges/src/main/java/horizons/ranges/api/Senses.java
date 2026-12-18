package horizons.ranges.api;

import java.util.List;

/**
 * The place round one column (senses.rs {@code Senses}).
 *
 * @param x the column asked for
 * @param z the column asked for
 * @param ground the ground's height (y)
 * @param water the water's level here ({@link #DRY} for none)
 * @param temperature the air at sea level in vanilla's biome temperature (snow under 0.15, plains 0.8, desert 2)
 * @param wetness how wet the land is (0 desert .. 1 rainforest and swamp): the map's rain, its rain shadows in it
 * @param aridity how far into the arid country (ecology::aridity): under 0 outside it, 0 at its edge, about 0.3 deep in
 * @param snowLine the snow line here (absolute y)
 * @param ice glacier ice: the share of the ground within about 40 blocks under ice
 * @param onIce whether the place itself is under glacier ice
 * @param exposure how the ground stands over the land about it: 0 in a hollow or on a valley floor, 1 on a crest or
 *     summit
 * @param trough how much of a glacial trough's (or fjord's) floor this is (0 to 1)
 * @param toSea the sea: how far (blocks)
 * @param seaDir the way to the sea (a unit vector x z, zero when none within 160)
 * @param cliffs how much of the coast nearest is cliff (0 to 1: land standing 8 or more over the water within a few
 *     blocks of it)
 * @param shore the nearest coast's shore at its waterline straight toward the sea (none past 160 blocks): for the
 *     beach's own detail in Horizon Wilds (shells and starfish on a warm sand beach, none on rock or shingle)
 * @param shoreClass that coast's climate (0 frozen, 1 cold, 2 temperate, 3 warm, 4 hot)
 * @param still still water (a lake, a pond, a tarn) within about 32 blocks: 0 to 1
 * @param streams the streams within earshot (176 blocks), nearest first, at most 8
 * @param flow how the water runs round the place, for the foam on it (Horizon Wilds)
 * @param falls the map's waterfalls (a drop of 10 or more) within 1500 blocks, nearest first, at most 12
 * @param vents the geothermal vents within 3000 blocks, nearest first, at most 48
 * @param volcanoes the volcanoes within 3000 blocks, nearest first (continents::peaks), for Horizon Wilds' smoke and
 *     embers
 * @param cave the caves under and about the place (caves/mod.rs: both tiers' lakes, falls and openings, at every
 *     depth)
 */
public record Senses(
        int x,
        int z,
        float ground,
        float water,
        float temperature,
        float wetness,
        float aridity,
        float snowLine,
        float ice,
        boolean onIce,
        float exposure,
        float trough,
        float toSea,
        float[] seaDir,
        float cliffs,
        Shore shore,
        int shoreClass,
        float still,
        List<Stream> streams,
        Flow flow,
        List<Fall> falls,
        List<Hot> vents,
        List<Volcano> volcanoes,
        CaveSense cave) {
    /** The water level that means no water (the map's {@code DRY}). */
    public static final float DRY = -10000.0f;
    /** Falls and geothermal vents: how far they are told (blocks). */
    public static final double FALL_REACH = 1500.0, VENT_REACH = 3000.0;
    /** Volcanoes: how far they are told (their smoke stands high, seen from far). */
    public static final double VOLCANO_REACH = 3000.0;
}
