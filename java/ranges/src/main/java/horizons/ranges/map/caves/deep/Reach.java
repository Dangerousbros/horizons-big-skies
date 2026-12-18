package horizons.ranges.map.caves.deep;

import java.util.HashMap;
import java.util.Map;

/**
 * The deep tier's places a player can get to, for {@code /ranges locate} (map/Locate): a river's sinkhole, the top
 * chambers of its passages and its water; a deep dark rift's ruin hall; a region's heart. Read from the sites' own
 * plans; nothing is built.
 */
public final class Reach {
    private Reach() {}

    /** A river's sinkhole: its middle, the map's ground there, the funnel's radius and the lowest open height; or null. */
    public static double[] sink(River r) {
        Ways w = r.ways;
        if (w == null || !Ways.ON || w.sink == null) return null;
        Ways.Sink s = w.sink;
        return new double[] {s.cx, s.cz, s.ground, s.big, s.bottom};
    }

    /** Whether a river's sinkhole opens block x y z (its funnel and shaft, as planned). */
    public static boolean sinkOpens(River r, int x, int y, int z) {
        Ways w = r.ways;
        if (w == null || !Ways.ON || w.sink == null) return false;
        boolean[] open = new boolean[1];
        w.sink.column(x, z, open, y);
        return open[0];
    }

    /** The floor (the first open block, x y z) of the chamber at the top of each of a river's passages. */
    public static int[][] passageTops(River r) {
        Ways w = r.ways;
        if (w == null || !Ways.ON) return new int[0][];
        int[][] out = new int[w.passages.length][];
        for (int i = 0; i < out.length; i++) {
            Ways.Passage p = w.passages[i];
            int e = p.n - 1;
            out[i] = new int[] {(int) Math.floor(p.x[e]), (int) Math.round(p.y[e]), (int) Math.floor(p.z[e])};
        }
        return out;
    }

    /** The river's water nearest x z: the course's point and its water's top block {x, y, z}. */
    public static int[] water(River r, double x, double z) {
        int best = 0;
        double bd = Double.MAX_VALUE;
        for (int k = 0; k < r.pts.length; k++) {
            double d = Math.hypot(r.pts[k][0] - x, r.pts[k][1] - z);
            if (d < bd) {
                bd = d;
                best = k;
            }
        }
        return new int[] {(int) Math.floor(r.pts[best][0]), r.level[best], (int) Math.floor(r.pts[best][1])};
    }

    /** A rift's ruin hall: its middle {x, z}. */
    public static double[] hall(Variants.Rift rift) {
        return rift.hall.domes.get(0).c().clone();
    }

    /**
     * Where a player can stand in a plan's column (the lowest block it opens with an open block over it and something
     * under it), or {@link Integer#MIN_VALUE}: what the plan sets, the last set at a height winning, as the fill.
     */
    public static int stand(Deep.Puts puts) {
        Map<Integer, String> set = new HashMap<>();
        for (int i = 0; i < puts.n; i++) if (puts.op[i] == Deep.Put.Op.SET) set.put(puts.y[i], puts.block[i]);
        int best = Integer.MIN_VALUE;
        for (Map.Entry<Integer, String> e : set.entrySet()) {
            int y = e.getKey();
            if (!open(e.getValue()) || !open(set.get(y + 1))) continue;
            String under = set.get(y - 1);
            if (under != null && open(under)) continue;
            if (best == Integer.MIN_VALUE || y < best) best = y;
        }
        return best;
    }

    private static boolean open(String b) {
        return b != null && (b.equals("minecraft:air") || b.equals("minecraft:cave_air"));
    }

    /** The standing place nearest the middle {x, z} of a plan, looked for out to 8 blocks: {x, y, z} or null. */
    public static int[] standNear(Deep.Plan plan, double[] mid) {
        return standNear((x, z, out) -> plan.column(x, z, out), mid);
    }

    /** {@link #standNear(Deep.Plan, double[])} for a region's heart. */
    public static int[] standNear(Cavern heart, double[] mid) {
        return standNear(heart::column, mid);
    }

    private interface Columns {
        void column(int x, int z, Deep.Puts out);
    }

    private static int[] standNear(Columns plan, double[] mid) {
        Deep.Puts puts = new Deep.Puts();
        int x0 = (int) Math.floor(mid[0]), z0 = (int) Math.floor(mid[1]);
        for (int r = 0; r <= 8; r++)
            for (int dz = -r; dz <= r; dz++)
                for (int dx = -r; dx <= r; dx++) {
                    if (Math.max(Math.abs(dx), Math.abs(dz)) != r) continue;
                    puts.clear();
                    plan.column(x0 + dx, z0 + dz, puts);
                    int y = stand(puts);
                    if (y != Integer.MIN_VALUE) return new int[] {x0 + dx, y, z0 + dz};
                }
        return null;
    }
}
