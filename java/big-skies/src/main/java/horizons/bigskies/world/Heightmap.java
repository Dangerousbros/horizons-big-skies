package horizons.bigskies.world;

/** The heightmap a column read starts from (horizon_sdk.rs {@code world::Heightmap}; glue.rs numbers them 1 to 4). */
public enum Heightmap {
    WORLD_SURFACE, MOTION_BLOCKING, MOTION_BLOCKING_NO_LEAVES, OCEAN_FLOOR;

    /** glue.rs {@code heightmap}: its number on the wire. */
    public int wire() {
        return ordinal() + 1;
    }

    /** glue.rs {@code heightmap_of}: null for a number that is none. */
    public static Heightmap ofWire(int h) {
        return h >= 1 && h <= 4 ? values()[h - 1] : null;
    }
}
