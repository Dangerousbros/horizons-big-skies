package horizons.ranges.map.caves.upper;

import static horizons.ranges.map.caves.upper.Upper.COVER;
import static horizons.ranges.map.caves.upper.Upper.FLOOR_MIN;

import horizons.ranges.map.Column;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.Caves.Chunk;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Port of continents/caves/upper/table.rs: the water table under the land (docs/caves-upper.md 3.5), cave lakes level
 * with the nearest river, lake or sea.
 *
 * <p>The level is read on a grid of NODE blocks: each node takes the level of the water nearest it (searched out to
 * REACH), and every column in the node's square takes the node's level. Beyond REACH of any water there is no table.
 * A cave fills only where its floor lies within LAKE_DEPTH under the level, and not where the water would stand beside
 * open air in the chunk, but where it stands at most FALL_MOST over a lower lake beside it: there it pours over, a
 * fall, written settled ({@link #fill}). Springs out into the streams are built at decoration ({@link Springs}).
 *
 * <p>Rust's {@code Option<i32>} levels are {@link #NONE} here.
 */
public final class Table {
    private Table() {}

    /** No level (Rust's None). */
    public static final int NONE = Integer.MIN_VALUE;

    public static final int NODE = 16;
    /** How far a node looks for water (blocks), and its step. */
    public static final int REACH = 128;
    private static final int STEP = 8;
    /** A lake's greatest depth: a cave whose floor lies deeper under the level is left dry. */
    public static final int LAKE_DEPTH = 6;
    /** The karst drains: its table stands this much under the water's level. */
    public static final int KARST_DROP = 3;
    /** A fall's greatest drop, a lake's top over the lower lake's (blocks). */
    public static final int FALL_MOST = 4;

    private record Key(long seed, int i, int j) {}

    /** The nodes' levels; Short.MIN_VALUE for None. */
    private static final ConcurrentHashMap<Key, Short> NODES = new ConcurrentHashMap<>();

    /** Forgets the nodes (a check that swaps the inputs between runs). */
    public static void forget() {
        NODES.clear();
    }

    /** The top water block's y of the water at a map column, if any (else NONE): a stream's or pond's, or the sea's (62). */
    public static int waterTop(Column c) {
        if (c.water > Column.DRY && c.water > c.bottom) return (int) Math.ceil(c.water) - 1;
        if (c.ground < 63.0f) return 62;
        return NONE;
    }

    /** The level of the water nearest grid node i j (world i*NODE, j*NODE), searched in square rings out to REACH. */
    private static int node(World world, int i, int j) {
        Key key = new Key(world.seed(), i, j);
        Short got = NODES.get(key);
        if (got != null) return got == Short.MIN_VALUE ? NONE : got;
        int cx = i * NODE, cz = j * NODE;
        boolean found = false;
        int fd = 0, ftop = 0;
        for (int r = 0; r <= REACH; r += STEP) {
            if (r == 0) {
                int top = waterTop(Caves.column(world, cx, cz));
                if (top != NONE) {
                    found = true;
                    fd = 0;
                    ftop = top;
                }
            } else {
                for (int k = -r; k < r; k += STEP) {
                    int[][] ring = {{k, -r}, {r, k}, {-k, r}, {-r, -k}};
                    for (int[] d : ring) {
                        int top = waterTop(Caves.column(world, cx + d[0], cz + d[1]));
                        if (top != NONE) {
                            int dd = d[0] * d[0] + d[1] * d[1];
                            if (!found || dd < fd) {
                                found = true;
                                fd = dd;
                                ftop = top;
                            }
                        }
                    }
                }
            }
            if (found) break;
        }
        int v = found ? ftop : NONE;
        if (NODES.size() > 400_000) NODES.clear();
        NODES.put(key, found ? (short) ftop : Short.MIN_VALUE);
        return found ? (short) v : NONE;
    }

    /**
     * The lake level (the top water block's y) at column x z: its node's, a little lower in the karst. NONE where there
     * is no table.
     */
    public static int lakeLevel(World world, int x, int z) {
        int i = (int) horizons.ranges.map.Ops.round((double) x / (double) NODE);
        int j = (int) horizons.ranges.map.Ops.round((double) z / (double) NODE);
        int top = node(world, i, j);
        if (top == NONE) return NONE;
        Column c = Caves.column(world, x, z);
        boolean karst = Karst.province(world, x, z, c) > 0.5;
        return top - (karst ? KARST_DROP : 0);
    }

    /**
     * The table's height at column x z, smooth between the nodes (for shapes that follow it, the karst's levels); NaN
     * where no node about it has water.
     */
    public static double smoothLevel(World world, int x, int z) {
        double fx = (double) x / (double) NODE, fz = (double) z / (double) NODE;
        int i = (int) Math.floor(fx), j = (int) Math.floor(fz);
        double u = fx - (double) i, v = fz - (double) j;
        double acc = 0.0;
        double weight = 0.0;
        int[][] at = {{0, 0}, {1, 0}, {0, 1}, {1, 1}};
        double[] ws = {(1.0 - u) * (1.0 - v), u * (1.0 - v), (1.0 - u) * v, u * v};
        for (int k = 0; k < 4; k++) {
            int l = node(world, i + at[k][0], j + at[k][1]);
            if (l != NONE) {
                acc += ws[k] * (double) l;
                weight += ws[k];
            }
        }
        return weight > 0.0 ? acc / weight : Double.NaN;
    }

    private static final int[][] NEAR4 = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}};

    /**
     * The cave lakes in a chunk: each column's open run at its lake level filled with water where the run's floor lies
     * within LAKE_DEPTH under it; then any column whose water would stand beside open air (in the chunk) left dry, and
     * again, till none does. {@code skip}: columns to leave (a lava tube's).
     */
    public static void fill(World world, Chunk chunk, boolean[] skip) {
        // (lo, hi): the water fills y in lo..=hi; runLo NONE for None
        int[] runLo = new int[256], runHi = new int[256];
        java.util.Arrays.fill(runLo, NONE);
        boolean any = false;
        for (int dz = 0; dz < 16; dz++) {
            for (int dx = 0; dx < 16; dx++) {
                int k = dz * 16 + dx;
                if (skip[k]) continue;
                int x = chunk.x0 + dx, z = chunk.z0 + dz;
                int level = lakeLevel(world, x, z);
                if (level == NONE) continue;
                Column c = Caves.column(world, x, z);
                if ((double) level < FLOOR_MIN || (double) level > (double) c.ground - COVER || level >= chunk.maxY) continue;
                if (chunk.look.at(x, level, z) != Cell.AIR) continue;
                int f = level - 1;
                while (f > level - LAKE_DEPTH - 1 && chunk.look.at(x, f, z) == Cell.AIR) f--;
                // the run's floor: ground (or water) within reach
                if (f <= level - LAKE_DEPTH - 1) continue;
                Cell fc = chunk.look.at(x, f, z);
                if (!(fc == Cell.SOLID || fc == Cell.ORE || fc == Cell.WATER)) continue;
                runLo[k] = f + 1;
                runHi[k] = level;
                any = true;
            }
        }
        if (!any) return;
        // (none on the chunk's edge: the next chunk's air is out of sight, and its lake may not match)
        for (int d = 0; d < 16; d++) {
            runLo[d] = NONE;
            runLo[240 + d] = NONE;
            runLo[d * 16] = NONE;
            runLo[d * 16 + 15] = NONE;
        }
        // the falls (design 3.5): where a lake's edge stands over a lower lake beside it, at most FALL_MOST higher, the
        // water pours over: a lip (flowing, level 1) at the upper lake's top in the lower lake's column, and a falling
        // column under it down to the lower lake. Any other lake beside the chunk's open air at its height is left
        // dry, and again, till none is (and a fall whose lakes went goes with them).
        int[] fallLo = new int[256], fallHi = new int[256];
        java.util.Arrays.fill(fallLo, NONE);
        for (int pass = 0; pass < 256; pass++) {
            java.util.Arrays.fill(fallLo, NONE);
            for (int dz = 0; dz < 16; dz++) {
                for (int dx = 0; dx < 16; dx++) {
                    int k = dz * 16 + dx;
                    if (runLo[k] == NONE) continue;
                    int hi = runHi[k];
                    for (int[] o : NEAR4) {
                        int nx = dx + o[0], nz = dz + o[1];
                        if (nx < 0 || nx >= 16 || nz < 0 || nz >= 16) continue;
                        int n = nz * 16 + nx;
                        if (runLo[n] == NONE) continue;
                        int low = runHi[n];
                        if (fallLo[n] != NONE || low >= hi || hi - low > FALL_MOST) continue;
                        int x = chunk.x0 + nx, z = chunk.z0 + nz;
                        boolean open = true;
                        for (int y = low + 1; y <= hi; y++) {
                            if (!(chunk.look.at(x, y, z) == Cell.AIR && !chunk.inStructure(x, y, z))) {
                                open = false;
                                break;
                            }
                        }
                        if (open) {
                            fallLo[n] = low;
                            fallHi[n] = hi;
                        }
                    }
                }
            }
            boolean changed = false;
            for (int dz = 0; dz < 16; dz++) {
                for (int dx = 0; dx < 16; dx++) {
                    int k = dz * 16 + dx;
                    if (runLo[k] == NONE) continue;
                    int lo = runLo[k], hi = runHi[k];
                    boolean leaks = false;
                    for (int[] o : NEAR4) {
                        int nx = dx + o[0], nz = dz + o[1];
                        if (nx < 0 || nx >= 16 || nz < 0 || nz >= 16) continue;
                        int n = nz * 16 + nx;
                        for (int y = lo; y <= hi; y++) {
                            boolean held = runLo[n] != NONE && y >= runLo[n] && y <= runHi[n];
                            boolean fall = fallLo[n] != NONE && y > fallLo[n] && y <= fallHi[n];
                            if (!held && !fall && chunk.look.at(chunk.x0 + nx, y, chunk.z0 + nz) == Cell.AIR) {
                                leaks = true;
                                break;
                            }
                        }
                        if (leaks) break;
                    }
                    if (leaks) {
                        runLo[k] = NONE;
                        changed = true;
                    }
                }
            }
            if (!changed) break;
        }
        for (int dz = 0; dz < 16; dz++) {
            for (int dx = 0; dx < 16; dx++) {
                int k = dz * 16 + dx;
                int x = chunk.x0 + dx, z = chunk.z0 + dz;
                if (runLo[k] != NONE) {
                    for (int y = runLo[k]; y <= runHi[k]; y++) {
                        if (!chunk.inStructure(x, y, z)) chunk.set.set(x, y, z, "minecraft:water");
                    }
                }
                if (fallLo[k] != NONE) {
                    int low = fallLo[k], lip = fallHi[k];
                    for (int y = low + 1; y < lip; y++) chunk.set.set(x, y, z, "minecraft:water[level=8]");
                    chunk.set.set(x, lip, z, "minecraft:water[level=1]");
                }
            }
        }
    }
}
