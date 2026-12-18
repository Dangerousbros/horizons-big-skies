package horizons.ranges.map.caves.deep;

import static horizons.ranges.map.caves.deep.Deep.hash3;

import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.deep.Region.Pen;
import java.util.ArrayList;
import java.util.List;

/**
 * Port of continents/caves/deep/pools.rs: the deep lush regions' pools (docs/caves.md 11): deep round pools sunk in the
 * caves' floors, with clay beds, for the lush caves' own water mobs (an axolotl spawns in water with clay under it; a
 * glow squid in water at y 30 or under with no light at all, so only deep water is dark).
 *
 * <p>A pool keeps its water in: every block round it and under it, to its brim, is rock; it is wholly inside its chunk
 * (two blocks from the sides at the least); and none is near a structure. The water is set as worldgen sets it.
 */
public final class Pools {
    private Pools() {}

    /** The pools' radius (to the brim's inner edge) and depth, at most. */
    static final int MAX_R = 4;
    static final int MAX_DEPTH = 10;

    /** Whether a cell holds water in: a rock or an ore, not a structure's. */
    private static boolean holds(Pen pen, int x, int y, int z) {
        Cell c = pen.vol.at(x, y, z);
        return (c == Cell.SOLID || c == Cell.ORE) && !pen.vol.guardAt(x, y, z);
    }

    private static boolean rockUnder(Pen pen, int x, int yf, int z, int depth) {
        for (int y = yf - depth; y < yf; y++) if (!holds(pen, x, y, z)) return false;
        return true;
    }

    /** The pools of a chunk of a deep lush region: run before its surfaces are dressed. */
    static int pools(Pen pen, List<Region> regions, long seed, List<int[][]> surfaces, Region.Strength strength) {
        int x0 = pen.chunk.x0, z0 = pen.chunk.z0;
        List<int[]> floors = new ArrayList<>();
        for (int[][] s : surfaces) {
            int[] p = s[0], d = s[1];
            if (!(d[0] == 0 && d[1] == 1 && d[2] == 0)) continue;
            int k = strength.k(p[0], p[1], p[2]);
            if (k >= 0 && regions.get(k).style == Region.Style.LUSH && strength.w(p[0], p[1], p[2]) > 0.4) floors.add(p);
        }
        if (floors.isEmpty()) return 0;
        // a pool in most chunks, now and then two
        int want = (hash3(seed, x0, 1, z0, 0xE000) < 0.7 ? 1 : 0) + (hash3(seed, x0, 2, z0, 0xE000) < 0.25 ? 1 : 0);
        int m = floors.size();
        double[] keys = new double[m];
        Integer[] order = new Integer[m];
        for (int i = 0; i < m; i++) {
            int[] f = floors.get(i);
            keys[i] = hash3(seed, x0 + f[0], f[1], z0 + f[2], 0xE001);
            order[i] = i;
        }
        java.util.Arrays.sort(order, (a, b) -> Double.compare(keys[a], keys[b]));
        int made = 0;
        for (int i : order) {
            if (made >= want) break;
            int[] p = floors.get(i);
            int wx = x0 + p[0], wz = z0 + p[2];
            int depth = Math.min(7 + (int) (hash3(seed, wx, p[1], wz, 0xE003) * 4.0), MAX_DEPTH);
            // the biggest and deepest that fits there (5 deep at the least)
            boolean done = false;
            for (int d = depth; d >= 5 && !done; d--)
                for (int r = MAX_R; r >= 2 && !done; r--) done = pool(pen, p, r, d);
            if (done) made++;
        }
        return made;
    }

    /** A pool of radius r and depth {@code depth} whose top water level is the floor block at local p's y. */
    private static boolean pool(Pen pen, int[] p, int r, int depth) {
        int px = p[0], yf = p[1], pz = p[2];
        // wholly inside the chunk, its rim too, two blocks from the sides
        if (px - r - 1 < 2 || px + r + 1 > 13 || pz - r - 1 < 2 || pz + r + 1 > 13 || r > MAX_R) return false;
        int cells = 0, open = 0;
        List<int[]> lip = new ArrayList<>();
        for (int v = -r - 1; v <= r + 1; v++)
            for (int u = -r - 1; u <= r + 1; u++) {
                int x = px + u, z = pz + v;
                boolean inside = u * u + v * v <= r * r;
                boolean rim = !inside && u * u + v * v <= (r + 1) * (r + 1) + 1;
                if (inside) {
                    cells++;
                    // the top: rock, or a dip (air over rock); rock from under it to under the bed
                    boolean top = holds(pen, x, yf, z) || pen.vol.free(x, yf, z) && holds(pen, x, yf - 1, z);
                    if (!top || !rockUnder(pen, x, yf, z, depth)) return false;
                    if (pen.vol.air(x, yf + 1, z)) open++;
                } else if (rim) {
                    // rock all round under the top; at the top rock, or a lip to build on rock
                    if (!rockUnder(pen, x, yf, z, depth)) return false;
                    if (!holds(pen, x, yf, z)) {
                        if (!pen.vol.free(x, yf, z)) return false;
                        lip.add(new int[] {x, yf, z});
                    }
                }
            }
        // a pool to see: half its top open to the cave at least, and not all lip
        if (open * 2 < cells || lip.size() * 3 > cells) return false;
        for (int[] q : lip) pen.put(q[0], q[1], q[2], "minecraft:clay", Cell.SOLID);
        for (int v = -r; v <= r; v++)
            for (int u = -r; u <= r; u++) {
                if (u * u + v * v > r * r) continue;
                int x = px + u, z = pz + v;
                pen.put(x, yf - depth, z, "minecraft:clay", Cell.SOLID);
                for (int y = yf - depth + 1; y <= yf; y++) pen.put(x, y, z, "minecraft:water", Cell.WATER);
            }
        return true;
    }

    /** An ancient plant for a moss floor of a deep lush region, by the floor's hash h (sparse), or null: a torchflower,
     * or a pitcher plant (its lower half, the upper set over it). */
    static String ancient(double h) {
        if (h >= 0.47 && h < 0.482) return "minecraft:torchflower";
        if (h >= 0.482 && h < 0.488) return "minecraft:pitcher_plant[half=lower]";
        return null;
    }
}
