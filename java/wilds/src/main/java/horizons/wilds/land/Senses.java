package horizons.wilds.land;

import java.util.List;

/**
 * What Ranges' map says round the player, as Wilds reads it (lib.rs {@code read_land}'s share of Ranges'
 * {@code Senses}: senses.rs's fields Wilds uses, in Wilds' own types, so nothing but the bridge names a Ranges class).
 *
 * @param exposure how the ground stands over the land about it: 0 in a hollow, 1 on a crest
 * @param toSea the sea: how far (blocks)
 * @param seaDir the way to the sea (x z, zero when none within 160)
 * @param cliffs how much of the coast nearest is cliff (0 to 1)
 * @param still still water within about 32 blocks (0 to 1)
 * @param aridity how far into the arid country: under 0 outside it, about 0.3 deep in
 * @param ice the share of the ground within about 40 blocks under glacier ice
 * @param onIce whether the place itself is under glacier ice
 * @param streams the streams within earshot, nearest first
 * @param falls the map's waterfalls within 1500 blocks, nearest first
 * @param vents the geothermal vents within 3000 blocks, nearest first
 * @param volcanoes the volcanoes within 3000 blocks, nearest first
 * @param caveRivers the running cave water the caves' senses tell of, its course's points 4 blocks apart
 * @param flowCorner the flow lattice's north-west point (x z); its points {@link #FLOW_STEP} apart, {@link #FLOW_N} a side
 * @param flowPoints the lattice's points row by row: current x, z and roughness, or null off a stream's water
 */
public record Senses(float exposure, float toSea, float[] seaDir, float cliffs, float still, float aridity, float ice,
        boolean onIce, List<Stream> streams, List<Fall> falls, List<Vent> vents, List<Volcano> volcanoes,
        List<RiverPoint> caveRivers, int[] flowCorner, List<float[]> flowPoints) {
    /** The flow lattice's spacing (blocks) and points a side (Ranges' {@code FLOW_STEP}, {@code FLOW_N}). */
    public static final int FLOW_STEP = 4, FLOW_N = 21;

    /** A stream within earshot: the nearest of its water (x y z its level), its current and its width. */
    public record Stream(float x, float y, float z, float speed, float width) {}

    /** A waterfall: the middle of its plunge on its pool's surface, its drop and its width. */
    public record Fall(float x, float y, float z, float drop, float width) {}

    /** What a geothermal vent is (Ranges' {@code Vent}). */
    public enum Kind { SPRING, GEYSER, STEAM, FISSURE }

    /**
     * A geothermal vent: where, what, how big, its site (0 Yellowstone, 1 Iceland, 2 the Dead Sea), and the bridge's
     * handle on Ranges' own (for {@link Land#geyser}).
     */
    public record Vent(float x, float y, float z, Kind kind, float size, int site, Object handle) {}

    /** A volcano: its crater's middle, radius and rim, its lava's level (NaN: dormant), and how far it is. */
    public record Volcano(float x, float z, float crater, float rim, float lava, float distance) {
        public boolean active() {
            return !Float.isNaN(lava);
        }
    }

    /** A point of a river under the rock: the middle of its water's top, the channel's width, the current's speed. */
    public record RiverPoint(float x, float y, float z, float width, float speed) {}
}
