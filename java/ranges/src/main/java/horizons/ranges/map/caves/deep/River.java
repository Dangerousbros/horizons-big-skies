package horizons.ranges.map.caves.deep;

import static horizons.ranges.map.caves.deep.Deep.FLOOR;
import static horizons.ranges.map.caves.deep.Deep.TOP;
import static horizons.ranges.map.caves.deep.Deep.hash3;
import static horizons.ranges.map.caves.deep.Deep.noise3;

import horizons.ranges.map.Geothermal;
import horizons.ranges.map.Ops;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.Caves.Sense;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * Port of continents/caves/deep/river.rs: a deep river (docs/caves.md 2.3), a tunnel 200 to 700 blocks long with a
 * channel down its middle and a walkway ledge each side. Its water is still source blocks, level by level, drawn
 * running; where its level steps down (a cascade, 1 to 4 blocks) the water is vanilla's own flowing and falling water,
 * written as the game would settle it:
 *
 * <ul>
 *   <li>the <b>lip</b>: each channel block downstream of the step that touches the upstream water's side holds flowing
 *       water one short of a source ({@code level=1}) at the upstream level, and under it falling water ({@code
 *       level=8}) down to the lower pool;
 *   <li>the ledges beside a step stand at the upper level, so the upper pool touches only rock or the lip.
 * </ul>
 *
 * <p>The river starts where water falls out of a slot in the rock into its first pool, and ends in a deep sump under a
 * low arch. Its tunnel is sealed below the walkway; above it vanilla's caves may break in, and (Java only) its
 * {@link Ways} lead up to the caves and in from the sky. Under a geothermal site a
 * stretch runs warm: magma in the walls, calcite ledges. An instance is Rust's {@code struct River}.
 */
public final class River implements Deep.Plan {
    /** Blocks between the course's points. */
    static final double STEP = 4.0;
    /** The walkway beside the channel (blocks), and the shell sealed round the tunnel. */
    static final double LEDGE = 2.5;
    static final double SHELL = 2.0;
    /** A course's length in points, least and most. */
    static final long POINTS0 = 70, POINTS1 = 200;
    /** The same in a cell's second round (Deep.why, Java only): shorter, so more cells find room for one. */
    static final long LAX_POINTS0 = 55, LAX_POINTS1 = 140;

    final long seed;
    final double[][] pts;
    final double[][] dir;
    final int[] level;
    final double[] half;
    final int[] depth;
    final double[] ledge;
    final double[] height;
    final boolean[] hot;
    /** (point index, drop): the cascades, the step lying between the point before and this one. */
    public final int[][] cascades;
    final double speed;
    /** Segments by 16-block bucket (each segment k is points k, k+1). */
    final Map<Long, int[]> grid;
    /** The highest block it sets: TOP, or a high river's own (Java only). */
    final int top;
    /** Its passages up to the caves and its sinkhole (Ways; Java only), set once the site is chosen; null before. */
    Ways ways;

    private River(long seed, double[][] pts, double[][] dir, int[] level, double[] half, int[] depth, double[] ledge,
            double[] height, boolean[] hot, int[][] cascades, double speed, Map<Long, int[]> grid, int top) {
        this.top = top;
        this.seed = seed;
        this.pts = pts;
        this.dir = dir;
        this.level = level;
        this.half = half;
        this.depth = depth;
        this.ledge = ledge;
        this.height = height;
        this.hot = hot;
        this.cascades = cascades;
        this.speed = speed;
        this.grid = grid;
    }

    private static long bucket(int bx, int bz) {
        return (long) bx << 32 | (bz & 0xFFFF_FFFFL);
    }

    /** Where a column lies on the course: the point it belongs to, and its distance from the line. */
    record On(int k, double d) {}

    On near(double x, double z) {
        int bx = (int) Math.floor(x / 16.0), bz = (int) Math.floor(z / 16.0);
        boolean any = false;
        double bd = 0.0, bt = 0.0;
        int bk = 0;
        for (int dz = -1; dz <= 1; dz++)
            for (int dx = -1; dx <= 1; dx++) {
                int[] segs = grid.get(bucket(bx + dx, bz + dz));
                if (segs == null) continue;
                for (int k : segs) {
                    double[] a = pts[k], b = pts[k + 1];
                    double vx = b[0] - a[0], vz = b[1] - a[1];
                    double len2 = vx * vx + vz * vz;
                    double t = Ops.clamp(((x - a[0]) * vx + (z - a[1]) * vz) / len2, 0.0, 1.0);
                    double d = Math.hypot(x - a[0] - t * vx, z - a[1] - t * vz);
                    if (!any || d < bd) {
                        any = true;
                        bd = d;
                        bk = k;
                        bt = t;
                    }
                }
            }
        return any ? new On(bt < 0.5 ? bk : bk + 1, bd) : null;
    }

    /** The least and most level two points each way of k. */
    int[] around(int k) {
        // (two points each way: beside a bend a block's nearest point can skip one)
        int lo = Math.max(k - 2, 0);
        int hi = Math.min(k + 2, level.length - 1);
        int mn = level[lo], mx = level[lo];
        for (int i = lo; i <= hi; i++) {
            mn = Math.min(mn, level[i]);
            mx = Math.max(mx, level[i]);
        }
        return new int[] {mn, mx};
    }

    private static final int DRY = Integer.MIN_VALUE;

    /** Whether column x z holds the channel's water, and at what level (DRY if not). */
    private int wet(int x, int z) {
        On on = near(x + 0.5, z + 0.5);
        if (on == null) return DRY;
        return on.d <= half[on.k] ? level[on.k] : DRY;
    }

    /** Whether block x y z lies in the channel (its bed, water or a lip: at or under the highest level about). */
    boolean channelAt(int x, int y, int z) {
        On on = near(x + 0.5, z + 0.5);
        if (on == null || on.d > half[on.k] + 0.5) return false;
        return y <= around(on.k)[1] && y >= level[on.k] - depth[on.k] - 1;
    }

    @Override
    public void column(int x, int z, Deep.Puts out) {
        On on = near(x + 0.5, z + 0.5);
        if (on == null) return;
        int k = on.k;
        double half = this.half[k], ledge = this.ledge[k];
        int depth = this.depth[k];
        double tw = half + ledge;
        if (on.d > tw + SHELL) return;
        int level = this.level[k];
        int[] lm = around(k);
        int lmin = lm[0], lmax = lm[1];
        boolean hot = this.hot[k];
        String rock = hot ? "minecraft:calcite" : "minecraft:deepslate";
        int base = lmin - depth - 2;
        double q = on.d / (tw + 0.5);
        double roofH = height[k] * Math.sqrt(Math.max(1.0 - q * q, 0.0));
        // under its top, with its rock over it (a lip can stand over the walkway's level: the air over it kept under its top too)
        int roof = Math.min(lmax + 1 + (int) Math.floor(roofH), top - 1);
        double fx = x, fz = z;
        if (on.d <= half) {
            // the channel: sealed under its bed, the bed, the water, a lip at a step, the tunnel's air
            for (int y = base; y < level - depth; y++) out.seal(y, "minecraft:deepslate");
            String bed = noise3(seed ^ 0xBED, fx, 0.0, fz, 9.0) > 0.1 ? "minecraft:sand" : "minecraft:gravel";
            out.set(level - depth, bed);
            for (int y = level - depth + 1; y <= level; y++) out.set(y, "minecraft:water");
            // the lip: upstream water at a side, higher
            int[] ups = new int[4];
            int nu = 0;
            int up = DRY;
            for (int[] d : new int[][] {{1, 0}, {-1, 0}, {0, 1}, {0, -1}}) {
                int w = wet(x + d[0], z + d[1]);
                if (w != DRY) {
                    ups[nu++] = w;
                    up = Math.max(up, w);
                }
            }
            int wtop = level;
            if (nu > 0 && up > level) {
                // vanilla keeps a lip (water level 1) where it is fed by one or two sources over falling water, or by
                // one source on a pool: else it would turn to a source or spread aside, so there a sill of rock
                int fed = 0;
                for (int i = 0; i < nu; i++) if (ups[i] == up) fed++;
                boolean settled = up == level + 1 ? fed < 2 : fed < 3;
                for (int y = level + 1; y < up; y++) out.set(y, settled ? "minecraft:water[level=8]" : rock);
                out.set(up, settled ? "minecraft:water[level=1]" : rock);
                wtop = up;
            }
            roof = Math.min(Math.max(roof, wtop + 2), top);
            for (int y = wtop + 1; y <= roof; y++) out.set(y, "minecraft:air");
            for (int y = roof + 1; y <= roof + 2; y++) out.damp(y, rock);
        } else if (on.d <= tw) {
            // the walkway: solid up to the highest level about, air over
            for (int y = base; y <= lmax; y++) out.seal(y, rock);
            roof = Math.min(Math.max(roof, lmax + 2), top);
            for (int y = lmax + 1; y <= roof; y++) out.set(y, "minecraft:air");
            for (int y = roof + 1; y <= roof + 2; y++) out.damp(y, rock);
        } else {
            // the shell: closed beside the walkway and the water, fluids kept out above
            for (int y = base; y <= lmax + 1; y++) out.seal(y, rock);
            for (int y = lmax + 2; y <= Math.min(lmax + 2 + (int) height[k], top); y++) out.damp(y, rock);
            if (hot && on.d <= tw + 1.0 && hash3(seed, x, lmax + 2, z, 0x3A6) < 0.35) out.set(lmax + 2, "minecraft:magma_block");
        }
    }

    /** The current at a block of the channel's still water (blocks a second, {east, south}), or null. */
    public float[] current(int x, int y, int z) {
        On on = near(x + 0.5, z + 0.5);
        if (on == null) return null;
        int k = on.k;
        if (on.d > half[k] || y > level[k] || y <= level[k] - depth[k]) return null;
        double speed = speedAt(k);
        double[] d = dir[k];
        return new float[] {(float) (d[0] * speed), (float) (d[1] * speed)};
    }

    /** The channel's water level at column x z and its current there, if the channel holds the column (else null). */
    public Deep.Channel channel(int x, int z) {
        On on = near(x + 0.5, z + 0.5);
        if (on == null) return null;
        int level = this.level[on.k];
        float[] c = current(x, level, z);
        return c == null ? null : new Deep.Channel(level, c[0], c[1]);
    }

    /** The current's speed along the course at its point k: quicker below a cascade, slower in the sump. */
    double speedAt(int k) {
        boolean below = false;
        for (int[] c : cascades) below |= k >= c[0] && k < c[0] + 3;
        boolean sump = k + 3 >= pts.length;
        return speed * (below ? 1.6 : sump ? 0.3 : 1.0);
    }

    /** The cascades (falls), the sump (a lake), and the channel's course every RIVER_STEP blocks (rivers), within r. */
    public void sense(int x, int z, int r, Sense sense) {
        double rr = r;
        double fx = x, fz = z;
        // the course: each stretch from point k to k + 1 walked in steps
        double carry = 0.0;
        for (int k = 0; k < Math.max(pts.length - 1, 0); k++) {
            double[] a = pts[k], b = pts[k + 1];
            double len = Math.hypot(b[0] - a[0], b[1] - a[1]);
            double t = carry;
            while (t < len) {
                double f = t / len;
                double[] p = {a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f};
                if (Math.hypot(p[0] - fx, p[1] - fz) <= rr) {
                    On on = near(p[0], p[1]);
                    if (on != null) {
                        int j = on.k;
                        sense.rivers.add(new Caves.River((float) p[0], (float) level[j] + 1.0f, (float) p[1],
                                (float) (2.0 * half[j]), (float) speedAt(j)));
                    }
                }
                t += Caves.RIVER_STEP;
            }
            carry = t - len;
        }
        for (int[] c : cascades) {
            double[] p = pts[c[0]];
            if (Math.hypot(p[0] - fx, p[1] - fz) <= rr)
                sense.falls.add(new Caves.Fall((float) p[0], (float) level[c[0] - 1] + 1.0f, (float) p[1], (float) c[1]));
        }
        int last = pts.length - 1;
        double[] p = pts[last];
        if (Math.hypot(p[0] - fx, p[1] - fz) <= rr)
            sense.lakes.add(new Caves.Lake((float) p[0], (float) level[last] + 1.0f, (float) p[1], (float) half[last] + 2.0f));
        if (ways != null) ways.sense(x, z, r, sense);
    }

    /** Its ways (Ways), or null. */
    public Ways ways() {
        return ways;
    }

    /** The course's points (for the preview's map). */
    public double[][] points() {
        return pts;
    }

    public int[] levels() {
        return level;
    }

    /** Rust's {@code Option<(River, ([i32; 3], [i32; 3]))>}. */
    public record Planned(River river, int[] min, int[] max) {}

    /** A river course in its cell (x0 z0 x1 z1) from about {@code at}, or null where the ground doesn't suit one. */
    public static Planned plan(World world, Ops.Rng rng, double[] at, double[] cell) {
        return plan(world, rng, at, cell, false);
    }

    /** {@link #plan}; if {@code lax} (a cell's second round of tries, Deep.why: Java only) shorter, with vanilla's lush
     * and dripstone caves let about the water. */
    public static Planned plan(World world, Ops.Rng rng, double[] at, double[] cell, boolean lax) {
        long seed = Ops.mix(world.seed(), rng.nextU64());
        int n = (int) Deep.rint(rng, lax ? LAX_POINTS0 : POINTS0, lax ? LAX_POINTS1 : POINTS1);
        // the course: a wandering walk, turned back toward the cell's middle near its edge
        double[] mid = {(cell[0] + cell[2]) / 2.0, (cell[1] + cell[3]) / 2.0};
        double a = rng.uniform(0.0, 2.0 * Math.PI);
        double[][] pts = new double[n][];
        pts[0] = at;
        for (int k = 1; k < n; k++) {
            double[] p = pts[k - 1];
            double edge = Math.min(Math.min(Math.min(p[0] - cell[0], cell[2] - p[0]), p[1] - cell[1]), cell[3] - p[1]);
            a += rng.normal() * 0.09;
            if (edge < 110.0) {
                double home = Math.atan2(mid[1] - p[1], mid[0] - p[0]);
                double turn = home - a;
                while (turn > Math.PI) turn -= 2.0 * Math.PI;
                while (turn < -Math.PI) turn += 2.0 * Math.PI;
                a += turn * 0.25;
            }
            pts[k] = new double[] {p[0] + STEP * Math.cos(a), p[1] + STEP * Math.sin(a)};
        }
        // never back within reach of itself: every pair of points apart along the course keeps two tunnels' widths and
        // their shells apart
        double clear = 2.0 * (3.2 + LEDGE + SHELL) + 4.0;
        int skip = (int) Math.ceil(2.0 * clear / STEP);
        // (hypot only where the squares can't tell: they are off by a few ulps at most, the margins a billionth)
        double far2 = clear * (1.0 + 1e-9) * (clear * (1.0 + 1e-9)), near2 = clear * (1.0 - 1e-9) * (clear * (1.0 - 1e-9));
        for (int i = 0; i < n; i++) {
            double px = pts[i][0], pz = pts[i][1];
            for (int j = i + skip; j < n; j++) {
                double dx = px - pts[j][0], dz = pz - pts[j][1];
                double s = dx * dx + dz * dz;
                if (s > far2) continue;
                if (s < near2 || Math.hypot(dx, dz) < clear) return Deep.no("crosses itself");
            }
        }
        double[][] dir = new double[n][];
        for (int k = 0; k < n; k++) {
            double[] p = pts[Math.max(k - 1, 0)], q = pts[Math.min(k + 1, n - 1)];
            double dx = q[0] - p[0], dz = q[1] - p[1];
            double l = Math.max(Math.hypot(dx, dz), 1e-9);
            dir[k] = new double[] {dx / l, dz / l};
        }
        // the cross-section along the course
        double[] half = new double[n];
        int[] depth = new int[n];
        double[] ledge = new double[n];
        for (int k = 0; k < n; k++) {
            half[k] = k < 2 ? 0.75 : 1.6 + 1.6 * (0.5 + 0.5 * noise3(seed, k, 0.0, 0.0, 30.0));
            depth[k] = noise3(seed ^ 1, k, 0.0, 0.0, 25.0) > 0.0 ? 3 : 2;
            ledge[k] = k < 2 ? 0.0 : LEDGE;
        }
        for (int k = Math.max(n - 3, 0); k < n; k++) depth[k] += 3;
        // the levels: a slot 3 over the first pool, then cascades of 1 to 4 where the course runs straight
        int l0 = (int) Deep.rint(rng, -27, -19);
        // the whole drop, the sump (its bed 6 under its water, and 4 of rock) kept over FLOOR
        int total = Math.min((int) Deep.rint(rng, 10, 27), l0 - FLOOR - 11);
        int[] drops = new int[n];
        drops[2] = 3;
        int left = total;
        int k = 6;
        while (left > 0 && k + 6 < n) {
            if (straight(dir, k, n) && rng.f64() < 0.28) {
                int d = Math.min((int) Deep.rint(rng, 1, 5), left);
                drops[k] = d;
                left -= d;
                k += 5;
            } else {
                k += 1;
            }
        }
        int[] level = new int[n];
        int l = l0 + 3;
        for (int i = 0; i < n; i++) {
            l -= drops[i];
            level[i] = l;
        }
        if (level[n - 1] - depth[n - 1] - 4 < FLOOR) return Deep.no("floor");
        List<int[]> cs = new ArrayList<>();
        for (int i = 0; i < n; i++) if (drops[i] > 0) cs.add(new int[] {i, drops[i]});
        int[][] cascades = cs.toArray(new int[0][]);
        // (Java only, RC3: some rivers run higher, y 0 to 50, among the ordinary caves, where the ground over them is deep
        // enough and clear; the same course, its levels lifted whole. Its own top then, in place of TOP.)
        int top = TOP;
        boolean high = false;
        if (Ways.ON && unit(seed, 0x4167L) < HIGH_SHARE) {
            int want = HIGH0 + (int) Math.floor(unit(seed, 0x4168L) * (HIGH1 - HIGH0 + 1));
            int shift = want - level[0];
            int bed = level[n - 1] + shift - depth[n - 1] - 4;
            if (bed < HIGH_BED) shift += HIGH_BED - bed;
            int[] lifted = new int[n];
            for (int i = 0; i < n; i++) lifted[i] = level[i] + shift;
            int liftedTop = lifted[0] + 14;
            if (lifted[0] <= HIGH_MAX && highSuits(world, pts, lifted, depth, liftedTop, lax)) {
                level = lifted;
                top = liftedTop;
                high = true;
            }
        }
        // the tunnel's height (6 to 10 over the walkway), low at the slot and the sump, and under its top
        double[] height = new double[n];
        for (int i = 0; i < n; i++) {
            double h = i < 2 ? 2.0 : i + 3 >= n ? 3.0 : 6.0 + 4.0 * (0.5 + 0.5 * noise3(seed ^ 2, i, 0.0, 0.0, 20.0));
            int lmax = Integer.MIN_VALUE;
            for (int j = Math.max(i - 1, 0); j <= Math.min(i + 1, n - 1); j++) lmax = Math.max(lmax, level[j]);
            height[i] = Math.min(h, (double) (top - 1 - (lmax + 1)));
        }
        for (int i = 2; i < n; i++) if (height[i] < 3.0) return Deep.no("height");
        // the ground: land all along, none of vanilla's lush, dripstone, sulfur caves or deep dark about the water
        int lo = level[n - 1] - 8;
        int hi = l0 + 12;
        List<Integer> checks = new ArrayList<>();
        for (int i = 0; i < n; i += 16) checks.add(i);
        checks.add(n - 1);
        for (int i : checks)
            if (!high && !Deep.groundSuits(world, Deep.Type.RIVER, pts[i], 10.0, lo, Math.min(hi, TOP), lax)) return Deep.no("ground");
        double reach = 1.6 + 3.2 + LEDGE + SHELL + 1.0;
        double x0 = Double.MAX_VALUE, z0 = Double.MAX_VALUE, x1 = -Double.MAX_VALUE, z1 = -Double.MAX_VALUE;
        for (double[] p : pts) {
            x0 = Math.min(x0, p[0]);
            z0 = Math.min(z0, p[1]);
            x1 = Math.max(x1, p[0]);
            z1 = Math.max(z1, p[1]);
        }
        if (!Deep.clearOfStructures(world, new double[] {x0, z0, x1, z1}, Arrays.asList(pts), reach))
            return Deep.no("structures");
        // a warm stretch under a geothermal site
        boolean[] hot = new boolean[n];
        for (int i = 0; i < n; i += 8) {
            double[] p = pts[i];
            boolean near = false;
            for (Geothermal.Site s : Geothermal.sitesNear(world, (int) p[0], (int) p[1]))
                near |= Math.hypot(s.x - p[0], s.z - p[1]) < s.r + 90.0;
            if (near) for (int h = Math.max(i - 8, 0); h < Math.min(i + 8, n); h++) hot[h] = true;
        }
        Map<Long, List<Integer>> lists = new HashMap<>();
        for (int i = 0; i < n - 1; i++) {
            double[] p = pts[i], q = pts[i + 1];
            double mx = (p[0] + q[0]) / 2.0, mz = (p[1] + q[1]) / 2.0;
            lists.computeIfAbsent(bucket((int) Math.floor(mx / 16.0), (int) Math.floor(mz / 16.0)), b -> new ArrayList<>()).add(i);
        }
        Map<Long, int[]> grid = new HashMap<>();
        for (var e : lists.entrySet()) grid.put(e.getKey(), e.getValue().stream().mapToInt(Integer::intValue).toArray());
        // a segment's reach (under 12 blocks) is inside the 3x3 buckets round any column it touches
        double speed = rng.uniform(0.6, 1.1);
        int r = (int) Math.ceil(reach) + 1;
        int ymin = level[n - 1] - depth[n - 1] - 3;
        int ymax = top;
        int[] min = {(int) Math.floor(x0) - r, ymin, (int) Math.floor(z0) - r};
        int[] max = {(int) Math.ceil(x1) + r, ymax, (int) Math.ceil(z1) + r};
        River river = new River(seed, pts, dir, level, half, depth, ledge, height, hot, cascades, speed, grid, top);
        return new Planned(river, min, max);
    }

    /** The share of rivers that try to run high (Java only), the first pool's level then (least, most), the lowest a
     * high river's bed goes, and the highest its first pool may be lifted to. */
    static final double HIGH_SHARE = 0.5;
    static final int HIGH0 = 14, HIGH1 = 36, HIGH_BED = -4, HIGH_MAX = 44;
    /** The rock a high river keeps between its top (the rock over its roof) and the ground or a surface water's bed. */
    static final float HIGH_COVER = 18.0f;

    private static double unit(long seed, long salt) {
        return (double) (Ops.mix(seed, salt) >>> 11) / (double) (1L << 53);
    }

    /**
     * Whether a high river (its levels lifted, its top) suits the ground: every 4th point of its course and a ring of 10
     * round it on land clear of the sea, with HIGH_COVER of rock between its top and the ground (or a surface water's
     * bed), off the volcanoes, the peaks' cores and the glaciers; none of vanilla's lush, dripstone, sulfur caves or deep
     * dark about the water (lax: the lush and dripstone let); and clear of the upper tier's caves (their volumes, and
     * the spans of every 4th point's column).
     */
    private static boolean highSuits(World world, double[][] pts, int[] level, int[] depth, int top, boolean lax) {
        int n = pts.length;
        int lo = level[n - 1] - depth[n - 1] - 4;
        for (int i = 0; i < n; i += 4) {
            for (int k = 0; k < 9; k++) {
                double px = pts[i][0], pz = pts[i][1];
                if (k > 0) {
                    double a = k * (2.0 * Math.PI) / 8.0;
                    px += 10.0 * Math.cos(a);
                    pz += 10.0 * Math.sin(a);
                }
                int x = (int) Math.floor(px), z = (int) Math.floor(pz);
                horizons.ranges.map.Column c = world.cachedColumn(x, z);
                if (c.toSea < Deep.SEA_CLEAR || c.peak == 2 || c.volcano != horizons.ranges.map.Peaks.At.NONE) return false;
                float g = c.ground;
                if (c.water > horizons.ranges.map.Column.DRY) g = Math.min(g, c.bottom);
                if (g - top < HIGH_COVER) return false;
                if (k == 0 && horizons.ranges.map.Glaciers.ice(world, x, z).t() > 0.0) return false;
            }
            if (!Deep.groundSuits(world, Deep.Type.RIVER, pts[i], 10.0, lo, top, lax)) return false;
            for (horizons.ranges.map.caves.upper.Upper.Span s : horizons.ranges.map.caves.upper.Upper.column(world,
                    (int) Math.floor(pts[i][0]), (int) Math.floor(pts[i][1])))
                if (s.hi() >= lo - 3 && s.lo() <= top + 3) return false;
        }
        double x0 = Double.MAX_VALUE, z0 = Double.MAX_VALUE, x1 = -Double.MAX_VALUE, z1 = -Double.MAX_VALUE;
        for (double[] p : pts) {
            x0 = Math.min(x0, p[0]);
            z0 = Math.min(z0, p[1]);
            x1 = Math.max(x1, p[0]);
            z1 = Math.max(z1, p[1]);
        }
        double reach = 1.6 + 3.2 + LEDGE + SHELL + 4.0;
        int cx = (int) ((x0 + x1) / 2), cz = (int) ((z0 + z1) / 2);
        int r = (int) Math.ceil(Math.max(x1 - x0, z1 - z0) / 2 + reach);
        for (Caves.Site s : horizons.ranges.map.caves.upper.Upper.sitesNear(world, cx, cz, r))
            if (s.maxX() >= x0 - reach && s.minX() <= x1 + reach && s.maxZ() >= z0 - reach && s.minZ() <= z1 + reach
                    && s.maxY() >= lo - 3 && s.minY() <= top + 3)
                return false;
        return true;
    }

    private static boolean straight(double[][] dir, int k, int n) {
        double[] a = dir[Math.max(k - 2, 0)], b = dir[Math.min(k + 1, n - 1)];
        return a[0] * b[0] + a[1] * b[1] > 0.94;
    }
}
