package horizons.ranges.api;

/**
 * A volcano: its crater's middle (world x z), its crater's radius (blocks) and rim (y), the lava's level in the crater
 * (y: its top block is a block under it) if it is active ({@link Float#NaN}: dormant), whether it stands in the sea (a
 * volcanic island), and how far it is (blocks).
 */
public record Volcano(float x, float z, float crater, float rim, float lava, boolean island, float distance) {
    /** Whether lava stands in its crater. */
    public boolean active() {
        return !Float.isNaN(lava);
    }
}
