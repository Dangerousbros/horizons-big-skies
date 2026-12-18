package horizons.ranges.map.caves.upper;

import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.Caves.Chunk;
import horizons.ranges.map.caves.Caves.Look;
import java.util.ArrayList;
import java.util.List;
import java.util.function.IntBinaryOperator;

/**
 * Port of continents/caves/upper/blend.rs: where the tier's caves meet vanilla's (docs/caves-upper.md 3.9), no sudden
 * change of rock at the join.
 * <ul>
 *   <li>At the fill ({@link #round}): after the tier's cuts, a fin of rock left between its cave and vanilla's (a block
 *       open on four of its six sides or more) is cut away, so the join is widened and rounded.
 *   <li>At decoration ({@link #decorate}): the rock faces of any cave within FADE blocks past a lava tube's wall take
 *       the tube's palette, and within FADE past an ice cavern's the cavern's ice; less and less of them the further
 *       out, in broad patches (smooth noise), so the palette fades into vanilla's stone.
 * </ul>
 */
public final class Blend {
    private Blend() {}

    /** How far past the tier's wall its palette fades out (blocks). */
    public static final double FADE = 14.0;

    private static final int[][] SIX = {{1, 0, 0}, {-1, 0, 0}, {0, 1, 0}, {0, -1, 0}, {0, 0, 1}, {0, 0, -1}};
    private static final int[][] FIVE = {{0, 0}, {1, 0}, {-1, 0}, {0, 1}, {0, -1}};

    /**
     * Cuts the fins of rock at the joins in the chunk's columns that hold the tier's cuts ({x, z, lo, hi} each), under
     * the ground's cover. {@code wet}: the chunk's columns (dz * 16 + dx) the tier fills with a fluid or seals.
     */
    public static void round(Chunk chunk, List<int[]> cuts, boolean[] wet, IntBinaryOperator ground) {
        int x0 = chunk.x0, z0 = chunk.z0;
        List<int[]> fins = new ArrayList<>();
        for (int[] cut : cuts) {
            int x = cut[0], z = cut[1], lo = cut[2], hi = cut[3];
            boolean byWet = false;
            for (int[] d : FIVE) {
                int ax = x + d[0], az = z + d[1];
                if (ax >= x0 && ax < x0 + 16 && az >= z0 && az < z0 + 16 && wet[(az - z0) * 16 + (ax - x0)]) {
                    byWet = true;
                    break;
                }
            }
            if (byWet) continue;
            int top = ground.applyAsInt(x, z) - (int) Upper.COVER / 2;
            int end = Math.min(hi + 3, top);
            for (int y = Math.max(lo - 3, chunk.minY + 1); y < end; y++) {
                if (chunk.look.at(x, y, z) != Cell.SOLID) continue;
                int open = 0;
                boolean w = false;
                for (int[] q : SIX) {
                    int qx = x + q[0], qz = z + q[2];
                    if (!(qx >= x0 && qx < x0 + 16 && qz >= z0 && qz < z0 + 16)) continue;
                    Cell k = chunk.look.at(qx, y + q[1], qz);
                    if (k == Cell.AIR) open++;
                    else if (k == Cell.WATER || k == Cell.LAVA) w = true;
                }
                if (open >= 4 && !w && !chunk.inStructure(x, y, z)) fins.add(new int[] {x, y, z});
            }
        }
        for (int[] p : fins) chunk.set.set(p[0], p[1], p[2], "minecraft:air");
    }

    /** The palette's fade on the cave faces of the chunk at x0 z0. */
    public static void decorate(World world, int x0, int z0, Look look, List<Placed> plan) {
        long seed = world.seed();
        Tubes.Near tn = Tubes.near(world, x0, z0);
        Cavern.Near cn = Cavern.near(world, x0, z0);
        if (tn.tubes.isEmpty() && cn.caverns.isEmpty()) return;
        for (int dz = 0; dz < 16; dz++) {
            for (int dx = 0; dx < 16; dx++) {
                int x = x0 + dx, z = z0 + dz;
                // (the nearer of a tube and a cavern: its palette, how far out, and the heights it reaches)
                Upper.Mat mat = null;
                double nOut = 0, nLo = 0, nHi = 0;
                double[] t = Tubes.beyond(tn, x, z);
                if (t != null && t[0] > 0.5 && t[0] < FADE) {
                    mat = Upper.Mat.TUBE_WALL;
                    nOut = t[0];
                    nLo = t[1] - t[2] - 5.0;
                    nHi = t[1] + t[2] + 6.0;
                }
                double[] c = Cavern.beyond(cn, x, z);
                if (c != null && c[0] > 2.0 && c[0] < FADE + 2.0 && (mat == null || c[0] - 2.0 < nOut)) {
                    mat = Upper.Mat.ICE_WALL;
                    nOut = c[0] - 2.0;
                    nLo = c[1] - 6.0;
                    nHi = c[1] + c[2] + 4.0;
                }
                if (mat == null) continue;
                double share = 1.0 - nOut / FADE;
                int lo = (int) nLo, hi = (int) nHi;
                for (int y = lo; y < hi; y++) {
                    if (look.at(x, y, z) != Cell.SOLID) continue;
                    boolean face = false;
                    for (int[] q : SIX) {
                        int qx = x + q[0], qz = z + q[2];
                        if (qx >> 4 == x0 >> 4 && qz >> 4 == z0 >> 4 && look.at(qx, y + q[1], qz) == Cell.AIR) {
                            face = true;
                            break;
                        }
                    }
                    if (!face) continue;
                    // broad patches: smooth noise against the share, a little grain at the edge
                    double fx = x, fy = y, fz = z;
                    double n = 0.5 + 0.5 * Ops.perlin(seed ^ 0xB1E0L, fx / 6.0 + fy / 9.0, fz / 6.0 - fy / 11.0);
                    if (n + 0.08 * (Upper.hash(seed ^ 0xB1E1L, x, y, z) - 0.5) < share) {
                        plan.add(new Placed(x, y, z, mat.block(seed, x, y, z)));
                    }
                }
            }
        }
    }
}
