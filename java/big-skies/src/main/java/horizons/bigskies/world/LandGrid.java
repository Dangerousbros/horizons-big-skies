package horizons.bigskies.world;

import java.util.List;

/**
 * A grid of land cells as asked (horizon_sdk.rs {@code LandGrid}): its north-west corner, cells' size (blocks), cells a
 * side, and the cells in rows north to south (null where unread).
 */
public record LandGrid(int cornerX, int cornerZ, int size, int n, List<LandCell> cells) {
    /** The cell holding block x z, or null. */
    public LandCell at(double x, double z) {
        double i = Math.floor((x - cornerX) / size);
        double j = Math.floor((z - cornerZ) / size);
        if (i < 0.0 || j < 0.0 || i >= n || j >= n) {
            return null;
        }
        return cells.get((int) j * n + (int) i);
    }
}
