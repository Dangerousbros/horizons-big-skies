package horizons.ranges.api;

import java.util.List;

/**
 * The caves' sense about a column (caves/mod.rs {@code Sense}), looked for within 48 blocks.
 *
 * @param lakes still cave water near the place: its middle (x y z: y the water's top) and reach (blocks)
 * @param falls water pouring underground (a spring, a fall in the water table): its top (x y z) and drop (blocks)
 * @param openings openings to the sky (a cave mouth, a skylight, a glacier portal): middle (x y z), size (blocks) and
 *     the way it faces (unit x y z: up for a skylight)
 * @param rivers running cave water (a deep river's channel): points along its course every {@link #RIVER_STEP}
 *     blocks, each the middle of the water's top (x y z), the channel's width and the current's speed there (blocks
 *     a second)
 */
public record CaveSense(List<Lake> lakes, List<Drop> falls, List<Opening> openings, List<RiverPoint> rivers) {
    /** How far apart {@code rivers} gives a river's course points (blocks). */
    public static final double RIVER_STEP = 4.0;

    public record Lake(float x, float y, float z, float reach) {}

    public record Drop(float x, float y, float z, float drop) {}

    public record Opening(float x, float y, float z, float size, float faceX, float faceY, float faceZ) {}

    public record RiverPoint(float x, float y, float z, float width, float speed) {}
}
