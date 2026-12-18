package horizons.ranges.map.caves.deep;

import static horizons.ranges.map.caves.deep.Deep.TOP;

import horizons.ranges.map.Ops;
import java.util.List;

/**
 * Port of continents/caves/deep/rooms.rs: what the deep tier's rooms share (docs/caves.md 9): the measured vanilla
 * amounts the probes compare against, the domed hall a deep dark rift ends in, and the dark-floor measure.
 */
public final class Rooms {
    private Rooms() {}

    /** An average vanilla geode's budding amethyst (caves_probe, seed 20261112). The deep caves add none. */
    public static final double VANILLA_GEODE_BUDDING = 25.3;
    /** Vanilla's copper ore in a chunk of these worlds (caves_probe's mean over 256 decorated chunks). */
    public static final double VANILLA_COPPER_PER_CHUNK = 126.9;

    private static int[][] bounds(double[] c, double[] r, double pad) {
        return new int[][] {
            {(int) Math.floor(c[0] - r[0] - pad), (int) Math.floor(c[1] - r[1] - pad), (int) Math.floor(c[2] - r[2] - pad)},
            {(int) Math.ceil(c[0] + r[0] + pad), (int) Math.ceil(c[1] + r[1] + pad), (int) Math.ceil(c[2] + r[2] + pad)}
        };
    }

    private static int[][] grow(int[][] a, int[][] b) {
        return new int[][] {
            {Math.min(a[0][0], b[0][0]), Math.min(a[0][1], b[0][1]), Math.min(a[0][2], b[0][2])},
            {Math.max(a[1][0], b[1][0]), Math.max(a[1][1], b[1][1]), Math.max(a[1][2], b[1][2])}
        };
    }

    /** A domed hall: a footprint (middle, radii), its floor's level, and its height. */
    public record Dome(double[] c, double[] r, int y0, double h) {}

    /** A set of domes (a hall and its grottos) with a terraced floor: the floor and roof over a column, if inside. */
    public static final class Domes {
        public final long seed;
        public final List<Dome> domes;

        public Domes(long seed, List<Dome> domes) {
            this.seed = seed;
            this.domes = domes;
        }

        /** How far out in the footprint a column is (under 1 inside), and the dome that holds it most (or null). */
        public record Reach(double v, Dome dome) {}

        public Reach reach(double x, double z) {
            double wob = 0.1 * Ops.fbm(seed, x, z, 26.0, 2);
            Reach best = null;
            for (Dome d : domes) {
                double qx = (x - d.c[0]) / d.r[0], qz = (z - d.c[1]) / d.r[1];
                double v = Math.sqrt(qx * qx + qz * qz) + wob;
                if (best == null || Double.compare(v, best.v) < 0) best = new Reach(v, d);
            }
            return best;
        }

        /** The terraces' step at a column (-2..2 blocks). */
        public int terrace(double x, double z) {
            return (int) Ops.round(2.4 * Ops.fbm(seed ^ 0x7E2, x, z, 24.0, 2));
        }

        /** The floor (its top block) and roof (its highest air) over a column, if the hall covers it (else null). */
        public int[] span(int x, int z) {
            double fx = x + 0.5, fz = z + 0.5;
            Reach rd = reach(fx, fz);
            if (rd == null) return null;
            double r = rd.v;
            Dome d = rd.dome;
            if (r >= 1.0) return null;
            int floor = d.y0 + terrace(fx, fz);
            double roof = (double) d.y0 + d.h * Math.pow(Math.sqrt(1.0 - r * r), 0.8) + 2.0 * Ops.fbm(seed ^ 0x500F, fx, fz, 14.0, 2);
            int top = Math.min((int) Math.floor(roof), TOP - 2);
            return top - floor >= 3 ? new int[] {floor, top} : null;
        }

        public int[][] bounds() {
            int[][] b = {{Integer.MAX_VALUE, Integer.MAX_VALUE, Integer.MAX_VALUE}, {Integer.MIN_VALUE, Integer.MIN_VALUE, Integer.MIN_VALUE}};
            for (Dome d : domes)
                b = grow(b, Rooms.bounds(new double[] {d.c[0], (double) d.y0 + d.h / 2.0, d.c[1]},
                        new double[] {d.r[0] * 1.15, d.h / 2.0 + 4.0, d.r[1] * 1.15}, 4.0));
            return b;
        }
    }

    /** A block's light for {@code darkFloor}: -1 solid, 0 open (light passes, a floor may be under it), else a source. */
    interface Light {
        int of(String block);
    }

    interface ColumnFn {
        void column(int x, int z, Deep.Puts out);
    }

    /**
     * The share of a site's floor (open blocks over a solid one) at block light 0, the light flooded from every source
     * the site's own columns put through their own open blocks.
     */
    static double darkFloor(int[][] box, ColumnFn column, Light light) {
        int[] min = box[0], max = box[1];
        int n0 = max[0] - min[0] + 1, n1 = max[1] - min[1] + 1, n2 = max[2] - min[2] + 1;
        int len = n0 * n1 * n2;
        // 0 solid, 1 open, 2 a source (not a floor's air)
        byte[] kind = new byte[len];
        byte[] lit = new byte[len];
        // (a FIFO: an array appended to, read from its head)
        int[] queue = new int[1024];
        int qh = 0, qt = 0;
        Deep.Puts out = new Deep.Puts();
        // the last put at each height of a column (Set or Seal): -1 none
        String[] last = new String[n1];
        // (each block's light worked out once)
        java.util.HashMap<String, Integer> lights = new java.util.HashMap<>();
        for (int z = min[2]; z <= max[2]; z++)
            for (int x = min[0]; x <= max[0]; x++) {
                out.clear();
                java.util.Arrays.fill(last, null);
                column.column(x, z, out);
                for (int i = 0; i < out.n; i++) {
                    int y = out.y[i];
                    if (y >= min[1] && y <= max[1] && (out.op[i] == Deep.Put.Op.SET || out.op[i] == Deep.Put.Op.SEAL))
                        last[y - min[1]] = out.block[i];
                }
                for (int yy = 0; yy < n1; yy++) {
                    String b = last[yy];
                    if (b == null) continue;
                    int i = (yy * n2 + (z - min[2])) * n0 + (x - min[0]);
                    Integer known = lights.get(b);
                    int l;
                    if (known != null) l = known;
                    else {
                        l = light.of(b);
                        lights.put(b, l);
                    }
                    if (l < 0) kind[i] = 0;
                    else if (l == 0) kind[i] = 1;
                    else {
                        kind[i] = 2;
                        lit[i] = (byte) l;
                        if (qt == queue.length) queue = java.util.Arrays.copyOf(queue, queue.length * 2);
                        queue[qt++] = i;
                    }
                }
            }
        int sx = 1, sz = n0, sy = n0 * n2;
        int[] next = new int[6];
        while (qh < qt) {
            int i = queue[qh++];
            int l = lit[i];
            if (l <= 1) continue;
            int x = i % n0, rest = i / n0;
            int z = rest % n2, y = rest / n2;
            int m = 0;
            if (x > 0) next[m++] = i - sx;
            if (x + 1 < n0) next[m++] = i + sx;
            if (z > 0) next[m++] = i - sz;
            if (z + 1 < n2) next[m++] = i + sz;
            if (y > 0) next[m++] = i - sy;
            if (y + 1 < n1) next[m++] = i + sy;
            for (int t = 0; t < m; t++) {
                int j = next[t];
                if (kind[j] == 1 && lit[j] < l - 1) {
                    lit[j] = (byte) (l - 1);
                    if (qt == queue.length) queue = java.util.Arrays.copyOf(queue, queue.length * 2);
                    queue[qt++] = j;
                }
            }
        }
        long floors = 0, dark = 0;
        for (int i = sy; i < len; i++)
            if (kind[i] == 1 && kind[i - sy] == 0) {
                floors++;
                if (lit[i] == 0) dark++;
            }
        return (double) dark / (double) Math.max(floors, 1);
    }
}
