package horizons.ranges.map.caves.upper;

import static horizons.ranges.map.caves.upper.Upper.AIR;
import static horizons.ranges.map.caves.upper.Upper.FLOOR_MIN;
import static horizons.ranges.map.caves.upper.Upper.OVERCUT;
import static horizons.ranges.map.caves.upper.Upper.add;
import static horizons.ranges.map.caves.upper.Upper.hash;
import static horizons.ranges.map.caves.upper.Upper.unit;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
import horizons.ranges.map.Surface;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.Caves.Kind;
import horizons.ranges.map.caves.Caves.Look;
import horizons.ranges.map.caves.Caves.Sense;
import horizons.ranges.map.caves.Caves.Site;
import horizons.ranges.map.caves.upper.Upper.Mat;
import horizons.ranges.map.caves.upper.Upper.Mode;
import horizons.ranges.map.caves.upper.Upper.Span;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Optional;

/**
 * Port of continents/caves/upper/cavern.rs: the great ice caverns (docs/caves-upper.md 3.3b). Under the high cold
 * country, now and then a frozen cavern a few hundred blocks long, winding along a mountain's side under the ice. It
 * swells and narrows along its length: a great chamber in its middle with a forest of ice pillars; halls either side
 * of it, and one or two narrows; chasms across its floor with blue-ice bridges, and under each a lower gallery; side
 * grottos. Its walls and roof are sheathed in ice; icicles, frozen falls, ledges, a snow floor; daylight through
 * crevasses and shafts; a passage climbs from its upper end out to the hillside: the way in.
 */
public final class Cavern {
    private Cavern() {}

    /** The caverns' cells (blocks), and the share of the cold cells that hold one. */
    public static final int CELL = 1024;
    private static final double SHARE = 0.7;
    /** A step along a cavern (blocks), and the most steps. */
    private static final double STEP = 6.0;
    private static final int STEPS = 64;
    /** The fewest steps a cavern needs (a destination, not a tunnel). */
    private static final int LEAST = 28;
    /** The rock over its roof, at the least (blocks under the lowest ground across it). */
    private static final double ROOF = 12.0;
    /** How far its floor may fall a step, and rise, as it is walked; and the steepest its floor's ramps are left. */
    private static final double FALL = 5.0;
    private static final double RISE = 1.0;
    private static final double EASE = 3.0;

    /**
     * A point along a cavern (Rust's {@code Pt = [f64; 7]}): x, z, floor, height, half-width, how much of the great
     * chamber it is (0..1), and how much of a narrows.
     */
    public static final int PX = 0, PZ = 1, PFLOOR = 2, PH = 3, PW = 4, PROOM = 5, PNARROW = 6;

    /** A chasm: the points it runs between, its bottom (the lower gallery's floor), and where its bridges cross. */
    public static final class Chasm {
        public final int a, b;
        public final double bottom, height;
        public final double[] bridges;

        Chasm(int a, int b, double bottom, double height, double[] bridges) {
            this.a = a;
            this.b = b;
            this.bottom = bottom;
            this.height = height;
            this.bridges = bridges;
        }
    }

    /** A cavern: its points, chasms, grottos ({x, z, floor, radius}), crevasses, daylight shafts, the way in, its box. */
    public static final class Cave {
        public final double[][] pts;
        public final List<Chasm> chasms;
        public final List<double[]> grottos;
        public final List<Integer> crevasses;
        /** The daylight shafts: {x, z, radius, the floor they light}. */
        public final List<double[]> shafts;
        /** The way in: unit x z from its first point, and length. */
        public final double aditX, aditZ, aditLen;
        public final double minX, minZ, maxX, maxZ;

        Cave(double[][] pts, List<Chasm> chasms, List<double[]> grottos, List<Integer> crevasses, List<double[]> shafts,
                double aditX, double aditZ, double aditLen, double minX, double minZ, double maxX, double maxZ) {
            this.pts = pts;
            this.chasms = chasms;
            this.grottos = grottos;
            this.crevasses = crevasses;
            this.shafts = shafts;
            this.aditX = aditX;
            this.aditZ = aditZ;
            this.aditLen = aditLen;
            this.minX = minX;
            this.minZ = minZ;
            this.maxX = maxX;
            this.maxZ = maxZ;
        }
    }

    private static final class Cache {
        long seed;
        final HashMap<Long, Optional<Cave>> map = new HashMap<>();
    }

    private static final ThreadLocal<Cache> CAVERNS = ThreadLocal.withInitial(Cache::new);

    /** Forgets this thread's caverns (a check that swaps the inputs between runs). */
    public static void forget() {
        CAVERNS.get().map.clear();
        BAND.get().caverns = null;
    }

    /** The cavern of cell (i, j), if it has one (else null). */
    public static Cave cavernIn(World world, int i, int j) {
        long seed = world.seed();
        Cache cache = CAVERNS.get();
        long key = ((long) i << 32) | (j & 0xFFFFFFFFL);
        if (cache.seed == seed) {
            Optional<Cave> c = cache.map.get(key);
            if (c != null) return c.orElse(null);
        }
        Cave c = make(world, i, j);
        if (cache.seed != seed || cache.map.size() > 4096) {
            cache.seed = seed;
            cache.map.clear();
        }
        cache.map.put(key, Optional.ofNullable(c));
        return c;
    }

    private static boolean cold(Column c) {
        return (double) c.ground > Surface.snowLine((double) c.temperature) - 30.0;
    }

    /** 1 at t = 0, falling smoothly to 0 at t = 1. */
    private static double bump(double t) {
        if (t >= 1.0) return 0.0;
        double c = Math.cos(t * (Math.PI / 2.0));
        return c * c;
    }

    private static final double[] ACROSS_S = {-1.0, -0.66, -0.33, 0.0, 0.33, 0.66, 1.0};
    private static final double[] ACROSS_T = {-0.5, 0.5};

    /** The lowest ground across a cavern at point k, out to reach either side. */
    private static double lowAcross(World world, double[][] pts, int n, int k, double reach) {
        double[] a, b;
        if (k + 1 < n) {
            a = pts[k];
            b = pts[k + 1];
        } else {
            a = pts[k - 1];
            b = pts[k];
        }
        double dx = b[0] - a[0], dz = b[1] - a[1];
        double l = Math.max(Ops.hypot(dx, dz), 1e-9);
        double nx = -dz / l, nz = dx / l;
        double low = Double.MAX_VALUE;
        for (double s : ACROSS_S) {
            for (double t : ACROSS_T) {
                double x = pts[k][0] + nx * s * reach + dx / l * t * STEP, z = pts[k][1] + nz * s * reach + dz / l * t * STEP;
                low = Math.min(low, (double) Caves.column(world, (int) x, (int) z).ground);
            }
        }
        return low;
    }

    /**
     * The top of vanilla's deep dark under column c (the rule deep/region.rs {@code dark_top} keeps, there with its
     * margin): it wins past depth 1.05 + 5e^2 under the ground, e the erosion over -0.375, in 128s of blocks.
     */
    public static double darkTop(Column c) {
        double e = Math.max((double) c.erosion + 0.375 - 0.03, 0.0);
        return Math.floor((double) c.ground - 128.0 * (1.05 - 0.04 + 5.0 * e * e));
    }

    /** The lowest floor a cavern may have: its biome band (floor - 2) clear of the deep dark by DARK_CLEAR. */
    private static final double DARK_CLEAR = 9.0;

    /** The lowest floor a cavern may have across point k, reach either side: over the deep dark under all of it. */
    private static double darkAcross(World world, double[][] pts, int n, int k, double reach) {
        double[] a, b;
        if (k + 1 < n) {
            a = pts[k];
            b = pts[k + 1];
        } else {
            a = pts[k - 1];
            b = pts[k];
        }
        double dx = b[0] - a[0], dz = b[1] - a[1];
        double l = Math.max(Ops.hypot(dx, dz), 1e-9);
        double nx = -dz / l, nz = dx / l;
        double top = -Double.MAX_VALUE;
        for (double s : ACROSS_S) {
            for (double t : ACROSS_T) {
                double x = pts[k][0] + nx * s * reach + dx / l * t * STEP, z = pts[k][1] + nz * s * reach + dz / l * t * STEP;
                top = Math.max(top, darkTop(Caves.column(world, (int) x, (int) z)));
            }
        }
        return top + DARK_CLEAR;
    }

    private static Cave make(World world, int i, int j) {
        long s = world.seed();
        if (u(s, i, j, 0) > SHARE) return null;
        double x = (double) (i * CELL) + 160.0 + u(s, i, j, 1) * (double) (CELL - 320);
        double z = (double) (j * CELL) + 160.0 + u(s, i, j, 2) * (double) (CELL - 320);
        Column c0 = Caves.column(world, (int) x, (int) z);
        if (!cold(c0) || c0.ground < 130.0f || c0.peak == 2 || c0.water > Column.DRY || c0.toSea < 96.0f) return null;
        double size = u(s, i, j, 3);
        double h0 = 24.0 + 14.0 * size, w0 = 12.0 + 7.0 * u(s, i, j, 4);
        // along the mountain's side (across the way the ground falls, so the rock over it keeps its depth), wandering
        double way = (u(s, i, j, 13) < 0.5 ? 1.0 : -1.0) * (Math.PI / 2.0);
        double heading = (double) c0.aspect + way;
        List<double[]> list = new ArrayList<>();
        double floor = Double.MAX_VALUE;
        for (int k = 0; k < STEPS; k++) {
            double env = 0.55 + 0.45 * Math.min(((double) k + 1.0) / 5.0, 1.0);
            double swell = 1.0 + 0.25 * Ops.perlin(s ^ 0xCA71L, (double) k / 6.0, (double) (i * 7 + j));
            double h = h0 * env * swell, w = Math.max(w0 * (0.6 + 0.4 * env) * swell, 6.0);
            // the lowest ground across it, and no volcano over it, nor the sea near
            double ax = Math.cos(heading), az = Math.sin(heading);
            double low = Double.MAX_VALUE;
            double dark = -Double.MAX_VALUE;
            for (double a : new double[] {-1.3, -0.6, 0.0, 0.6, 1.3}) {
                Column c = Caves.column(world, (int) (x - az * a * w), (int) (z + ax * a * w));
                // (a stream over it is fine: its roof keeps ROOF under the lowest ground, the stream's bed included)
                if (c.peak == 2 || c.ground < 90.0f || (double) c.toSea < 48.0) {
                    low = -Double.MAX_VALUE;
                    break;
                }
                low = Math.min(low, (double) c.ground);
                dark = Math.max(dark, darkTop(c) + DARK_CLEAR);
            }
            if (low == -Double.MAX_VALUE) break;
            double f = Math.min(low - ROOF - h, floor + RISE);
            if (floor < Double.MAX_VALUE && f < floor - FALL) {
                f = floor - FALL;
                h = low - ROOF - f;
            }
            if (h < 10.0 || f < FLOOR_MIN + 6.0 || f < dark) break;
            floor = Math.floor(f);
            list.add(new double[] {x, z, floor, h, w, 0.0, 0.0});
            heading += 0.45 * Ops.perlin(s ^ 0xCA72L, (double) k / 4.0, (double) (j * 7 - i));
            // (back toward the level way along the slope, so it keeps under the mountain)
            Column c = Caves.column(world, (int) x, (int) z);
            double down = (double) c.aspect + way;
            double turn = Ops.remEuclid(down - heading + Math.PI, 2.0 * Math.PI) - Math.PI;
            heading += 0.3 * turn;
            x += Math.cos(heading) * STEP;
            z += Math.sin(heading) * STEP;
        }
        if (list.size() < LEAST) return null;
        double[][] pts = list.toArray(new double[0][]);
        int n = pts.length;
        double nf = n;
        // its far end tapered
        for (int k = 0; k < 4; k++) {
            double t = ((double) k + 1.0) / 5.0;
            pts[n - 1 - k][3] *= 0.4 + 0.6 * t;
            pts[n - 1 - k][4] *= 0.5 + 0.5 * t;
        }
        // the great chamber, and the narrows either side of it
        double m = nf * (0.42 + 0.16 * u(s, i, j, 14));
        double half = Ops.clamp(nf / 6.0, 6.0, 9.0);
        double hc = 52.0 + 18.0 * u(s, i, j, 15), wc = 31.0 + 6.0 * u(s, i, j, 16);
        List<Double> narrows = new ArrayList<>();
        double[] ats = {m - half - 5.0 - 4.0 * u(s, i, j, 17), m + half + 5.0 + 4.0 * u(s, i, j, 18)};
        for (int q = 0; q < 2; q++) {
            double at = ats[q];
            if (at > 5.0 && at < nf - 7.0 && (q == 0 || u(s, i, j, 19) < 0.7)) narrows.add(at);
        }
        double[] lift = new double[n];
        java.util.Arrays.fill(lift, -Double.MAX_VALUE);
        for (int k = 0; k < n; k++) {
            double kf = k;
            double room = bump(Math.abs(kf - m) / half);
            double narrow = 0.0;
            for (double a : narrows) narrow = Math.max(narrow, bump(Math.abs(kf - a) / 2.5));
            {
                double[] p = pts[k];
                p[3] += (hc - p[3]) * room;
                p[4] += (wc - p[4]) * room;
                p[3] += (11.0 - p[3]) * narrow;
                p[4] += (5.5 - p[4]) * narrow;
                p[5] = room;
                p[6] = narrow;
            }
            if (room > 0.0) {
                // (its floor sunk so the roof keeps ROOF under the ground across its new width)
                double top = lowAcross(world, pts, n, k, pts[k][4] * 1.2) - ROOF;
                double[] p = pts[k];
                if (p[2] + p[3] > top) p[2] = Math.floor(top - p[3]);
                double least = Math.max(FLOOR_MIN + 6.0, Math.ceil(darkAcross(world, pts, n, k, pts[k][4] * 1.2)));
                // (over the deep dark by a chasm's depth too, where the roof leaves it 45 tall: room for its chasm)
                if (top - (least + 12.0 * room) >= 45.0 && pts[k][2] < least + 12.0 * room) least += Math.ceil(12.0 * room);
                lift[k] = least;
                if (p[2] < least) {
                    p[2] = least;
                    p[3] = Math.max(top - p[2], 10.0);
                }
            }
        }
        // the floor eased into ramps no steeper than EASE a step (sunk, the roof kept where it was)
        for (int pass = 0; pass < 2; pass++) {
            for (int k = 1; k < n; k++) {
                double lim = pts[k - 1][2] + EASE;
                if (pts[k][2] > lim) {
                    double d = pts[k][2] - lim;
                    pts[k][2] -= d;
                    pts[k][3] += d;
                }
            }
            for (int k = n - 2; k >= 0; k--) {
                double lim = pts[k + 1][2] + EASE;
                if (pts[k][2] > lim) {
                    double d = pts[k][2] - lim;
                    pts[k][2] -= d;
                    pts[k][3] += d;
                }
            }
        }
        // (and kept over the deep dark: a floor the easing sank into it raised again, its roof kept)
        double[] least = new double[n];
        for (int k = 0; k < n; k++) least[k] = Math.ceil(darkAcross(world, pts, n, k, pts[k][4] * 1.2));
        for (int k = 0; k < n; k++) {
            double[] p = pts[k];
            double l = Math.max(least[k], lift[k]);
            if (p[2] < l) {
                double d = l - p[2];
                p[2] += d;
                p[3] = Math.max(p[3] - d, 8.0);
            }
        }
        // the chasms, with a gallery under each: one across the great chamber, and one more along the rest if long
        List<Chasm> chasms = new ArrayList<>();
        {
            int a = (int) Ops.round(m - 2.0), b = (int) Ops.round(m + 2.0);
            addChasm(chasms, pts, least, n, a, b, 18.0 + 6.0 * u(s, i, j, 20), new double[] {(double) a + 1.0, (double) b - 1.0});
        }
        if (n >= 36) {
            int at = u(s, i, j, 21) < 0.5 ? (int) (nf * 0.18) : (int) (nf * 0.8);
            int a = at, b = at + 3;
            boolean clear = true;
            for (double q : narrows) clear &= Math.abs(q - (double) at) > 6.0;
            if (b + 4 < n && clear) addChasm(chasms, pts, least, n, a, b, 14.0 + 6.0 * u(s, i, j, 22), new double[] {(double) (a + b) / 2.0});
        }
        // the grottos: three to five, off its walls, domed
        List<double[]> grottos = new ArrayList<>();
        int want = 3 + (int) (u(s, i, j, 23) * 3.0);
        for (int t = 0; t < 24; t++) {
            if (grottos.size() >= want) break;
            int k = 5 + (int) (unit(s, i, j, 0xCB0L + t) * (nf - 10.0));
            double[] p = pts[k];
            boolean byChasm = false;
            for (Chasm ch : chasms) byChasm |= k + 2 >= ch.a && k <= ch.b + 2;
            if (p[6] > 0.05 || byChasm) continue;
            double[] q = pts[k + 1];
            double dx = q[0] - p[0], dz = q[1] - p[1];
            double l = Math.max(Ops.hypot(dx, dz), 1e-9);
            double side = unit(s, i, j, 0xCC0L + t) < 0.5 ? 1.0 : -1.0;
            double r = 7.0 + 5.0 * unit(s, i, j, 0xCD0L + t);
            double off = p[4] + 0.45 * r;
            double gx = p[0] - dz / l * side * off, gz = p[1] + dx / l * side * off;
            double gf = p[2] + 1.0 + Math.floor(2.0 * unit(s, i, j, 0xCE0L + t));
            double ground = Double.MAX_VALUE;
            double dark = -Double.MAX_VALUE;
            for (double[] o : new double[][] {{0.0, 0.0}, {1.0, 0.0}, {-1.0, 0.0}, {0.0, 1.0}, {0.0, -1.0}}) {
                Column c = Caves.column(world, (int) (gx + o[0] * (r + 2.5)), (int) (gz + o[1] * (r + 2.5)));
                ground = Math.min(ground, (double) c.ground);
                dark = Math.max(dark, darkTop(c) + DARK_CLEAR);
            }
            if (gf < dark) continue;
            r = Math.min(r, (ground - ROOF - gf) / 1.1);
            boolean crowded = false;
            for (double[] g : grottos) crowded |= Ops.hypot(g[0] - gx, g[1] - gz) < g[3] + r + 14.0;
            if (r < 5.0 || crowded) continue;
            grottos.add(new double[] {gx, gz, gf, r});
        }
        // the crevasses: two to four, where the roof is thinnest (and the rim is safe, as a shaft's)
        List<Integer> crevasses = new ArrayList<>();
        List<Integer> order = new ArrayList<>();
        for (int k = 4; k < n - 4; k++) {
            if (pts[k][6] < 0.05 && !Double.isNaN(rim(world, pts[k][0], pts[k][1], 3.0))) order.add(k);
        }
        double[] roofOf = new double[n];
        for (int k : order) roofOf[k] = (double) Caves.column(world, (int) pts[k][0], (int) pts[k][1]).ground - pts[k][2] - pts[k][3];
        // (Rust's sort_by is stable)
        order.sort((a, b) -> Double.compare(roofOf[a], roofOf[b]));
        for (int k : order) {
            if (crevasses.size() >= 2 + (int) (u(s, i, j, 12) * 3.0)) break;
            boolean apart = true;
            for (int cv : crevasses) apart &= Math.abs(cv - k) >= 8;
            if (apart) crevasses.add(k);
        }
        // the daylight shafts: three to five over the great chamber, off its middle, one over each chasm between its
        // bridges (the light falls past them into the gallery), and one into each grotto
        List<double[]> shafts = new ArrayList<>();
        // (the chasms' first, so the light reaches their galleries: between the bridges, or either side of one)
        for (Chasm ch : chasms) {
            double[] tries = ch.bridges.length >= 2
                    ? new double[] {(ch.bridges[0] + ch.bridges[1]) / 2.0, ch.bridges[0] - 0.75, ch.bridges[1] + 0.75}
                    : new double[] {ch.bridges[0] + 0.75, ch.bridges[0] - 0.75};
            for (double mid : tries) {
                int before = shafts.size();
                double[] q = at(pts, n, mid);
                tryShaft(world, q[0], q[1], 3.5, ch.bottom, q[2] + q[3], shafts);
                if (shafts.size() > before) break;
            }
        }
        double[][] chamber = {{-0.75, 0.3}, {-0.45, -0.35}, {-0.15, 0.4}, {0.15, -0.4}, {0.45, 0.35}, {0.75, -0.3}, {0.0, 0.0}};
        for (double[] ts : chamber) {
            double t = ts[0], side = ts[1];
            double[] q = at(pts, n, m + t * half);
            double r = 4.0 + 2.0 * unit(s, i, j, 0xCF0L + (long) ((t + 1.0) * 10.0));
            double sx = q[0] + q[5] * side * q[4], sz = q[1] + q[6] * side * q[4];
            tryShaft(world, sx, sz, r, q[2], q[2] + q[3], shafts);
        }
        for (double[] g : grottos) tryShaft(world, g[0], g[1], 2.2, g[2], g[2] + g[3] * 1.1, shafts);
        // the way in: back up the valley from its first point, climbing out to the ground
        double bx = pts[0][0] - pts[1][0], bz = pts[0][1] - pts[1][1];
        double bl = Math.max(Ops.hypot(bx, bz), 1e-9);
        double rise = Math.max((double) c0.ground - pts[0][2], 0.0);
        double aditX = bx / bl, aditZ = bz / bl, aditLen = rise * 1.7 + 12.0;
        double reach = aditLen + 4.0;
        double[] min = {Double.MAX_VALUE, Double.MAX_VALUE};
        double[] max = {-Double.MAX_VALUE, -Double.MAX_VALUE};
        for (double[] p : pts) {
            for (int a = 0; a < 2; a++) {
                min[a] = Math.min(min[a], p[a] - p[4] * 1.2 - 6.0);
                max[a] = Math.max(max[a], p[a] + p[4] * 1.2 + 6.0);
            }
        }
        for (double[] g : grottos) {
            for (int a = 0; a < 2; a++) {
                min[a] = Math.min(min[a], g[a] - g[3] - 6.0);
                max[a] = Math.max(max[a], g[a] + g[3] + 6.0);
            }
        }
        double[] adit = {aditX, aditZ};
        for (int a = 0; a < 2; a++) {
            double e = pts[0][a] + adit[a] * reach;
            min[a] = Math.min(min[a], e - 6.0);
            max[a] = Math.max(max[a], e + 6.0);
        }
        return new Cave(pts, chasms, grottos, crevasses, shafts, aditX, aditZ, aditLen, min[0], min[1], max[0], max[1]);
    }

    private static double u(long s, int i, int j, long salt) {
        return unit(s, i, j, 0xCA0L + salt);
    }

    private static void addChasm(List<Chasm> chasms, double[][] pts, double[] least, int n, int a, int b, double depth, double[] bridges) {
        int lo = Math.max(a - 5, 0), hi = Math.min(b + 5, n - 1);
        double floor = Double.MAX_VALUE;
        for (int k = lo; k <= hi; k++) floor = Math.min(floor, pts[k][2]);
        double own = Double.MAX_VALUE;
        for (int k = a; k <= b; k++) own = Math.min(own, pts[k][2]);
        // (the chasm itself over the deep dark; its galleries beyond, column by column, in `column`)
        double dark = -Double.MAX_VALUE;
        for (int k = a; k <= b; k++) dark = Math.max(dark, least[k]);
        double bottom = Math.floor(Math.max(Math.max(Math.max(floor, own - 6.0) - depth, FLOOR_MIN + 2.0), dark));
        // (its galleries under the floor either side keep 5 of rock under it; over the deep dark there may be none)
        double height = Math.min(floor - bottom - 5.0, 10.0);
        height = height >= 3.0 ? height : 0.0;
        // (8 deep at the least, where the deep dark under it allows no more)
        if (own - bottom >= 8.0 && (height >= 5.0 || dark > FLOOR_MIN + 2.0)) chasms.add(new Chasm(a, b, bottom, height, bridges));
    }

    /** Along the cavern at k: {x, z, floor, height, half-width, nx, nz} (Rust's {@code at} closure). */
    private static double[] at(double[][] pts, int n, double k) {
        int i = Math.min((int) Math.max(k, 0.0), n - 2);
        double t = Ops.clamp(k - (double) i, 0.0, 1.0);
        double[] a = pts[i], b = pts[i + 1];
        double[] q = new double[7];
        for (int c = 0; c < 5; c++) q[c] = a[c] + t * (b[c] - a[c]);
        double dx = b[0] - a[0], dz = b[1] - a[1];
        double l = Math.max(Ops.hypot(dx, dz), 1e-9);
        q[5] = -dz / l;
        q[6] = dx / l;
        return q;
    }

    private static void tryShaft(World world, double x, double z, double r, double floor, double roof, List<double[]> shafts) {
        for (double[] q : shafts) {
            if (Ops.hypot(q[0] - x, q[1] - z) < q[2] + r + 3.0) return;
        }
        double g = rim(world, x, z, r);
        if (!Double.isNaN(g) && g - roof >= 4.0) shafts.add(new double[] {x, z, r, floor});
    }

    /**
     * Whether a shaft of radius r may open to the sky at x z, as a sinkhole may (Karst): no water or volcano at it,
     * water no nearer than 16 blocks, and gentle ground all round its funnel. The ground at its middle, if so (else NaN).
     */
    private static double rim(World world, double x, double z, double r) {
        Column c = Caves.column(world, (int) x, (int) z);
        if (c.water > Column.DRY || c.peak == 2 || c.toWater < 16.0f || (double) c.toSea < 48.0) return Double.NaN;
        double g = c.ground;
        double ring = r + 4.0;
        for (int k = 0; k < 12; k++) {
            double a = (double) k * (2.0 * Math.PI) / 12.0;
            Column n = Caves.column(world, (int) (x + Math.cos(a) * ring), (int) (z + Math.sin(a) * ring));
            if (n.water > Column.DRY || n.peak == 2 || n.toWater < 10.0f || Math.abs((double) n.ground - g) > 9.0) return Double.NaN;
        }
        return g;
    }

    public static final class Near {
        public final List<Cave> caverns;

        Near(List<Cave> caverns) {
            this.caverns = caverns;
        }
    }

    /** The caverns that may reach the chunk at x0 z0. */
    public static Near near(World world, int x0, int z0) {
        int reach = (int) ((double) STEPS * STEP) + 300;
        int i0 = Math.floorDiv(x0 - reach, CELL), i1 = Math.floorDiv(x0 + 16 + reach, CELL);
        int j0 = Math.floorDiv(z0 - reach, CELL), j1 = Math.floorDiv(z0 + 16 + reach, CELL);
        List<Cave> caverns = new ArrayList<>();
        for (int j = j0; j <= j1; j++) {
            for (int i = i0; i <= i1; i++) {
                Cave c = cavernIn(world, i, j);
                if (c != null && c.maxX >= (double) x0 && c.minX <= (double) (x0 + 16) && c.maxZ >= (double) z0 && c.minZ <= (double) (z0 + 16)) {
                    caverns.add(c);
                }
            }
        }
        return new Near(caverns);
    }

    /**
     * Along a cavern from x z: the nearest point's distance, its interpolated values, which segment (and how far along
     * it, 0..1), and the side (+1 left of the way, -1 right). Written into {@code q} (7 values); returns
     * {d, k, u, side}.
     */
    private static double[] nearest(Cave c, double fx, double fz, double[] q) {
        double bd = Double.MAX_VALUE, bk = 0, bu = 0.0, bside = 1.0;
        java.util.Arrays.fill(q, 0.0);
        double[][] pts = c.pts;
        for (int k = 0; k + 1 < pts.length; k++) {
            double[] a = pts[k], b = pts[k + 1];
            double vx = b[0] - a[0], vz = b[1] - a[1];
            double u = Ops.clamp(((fx - a[0]) * vx + (fz - a[1]) * vz) / Math.max(vx * vx + vz * vz, 1e-9), 0.0, 1.0);
            double ex = fx - a[0] - u * vx, ez = fz - a[1] - u * vz;
            double d = Ops.hypot(ex, ez);
            if (d < bd) {
                for (int n = 0; n < 7; n++) q[n] = a[n] + u * (b[n] - a[n]);
                bd = d;
                bk = k;
                bu = u;
                bside = vx * ez - vz * ex >= 0.0 ? 1.0 : -1.0;
            }
        }
        return new double[] {bd, bk, bu, bside};
    }

    /**
     * How far column x z lies outside the nearest cavern's wall (blocks past its half-width; below 0 inside), and the
     * cavern's floor and height there: {out, floor, h}, or null. For the palette's fade (Blend) and the dripstone.
     */
    public static double[] beyond(Near near, int x, int z) {
        double fx = (double) x + 0.5, fz = (double) z + 0.5;
        double[] best = null;
        double[] q = new double[7];
        for (Cave c : near.caverns) {
            if (!(fx >= c.minX - 16.0 && fx <= c.maxX + 16.0 && fz >= c.minZ - 16.0 && fz <= c.maxZ + 16.0)) continue;
            double[] nr = nearest(c, fx, fz, q);
            double d = nr[0];
            double o0 = d - q[4], o1 = q[2], o2 = q[3];
            for (double[] g : c.grottos) {
                double dg = Ops.hypot(fx - g[0], fz - g[1]) - g[3];
                if (dg < o0) {
                    o0 = dg;
                    o1 = g[2];
                    o2 = g[3] * 1.1;
                }
            }
            for (Chasm ch : c.chasms) {
                if (o0 < 0.0 && q[2] > ch.bottom && (d / q[4]) < 0.6) {
                    double lo = (double) ch.a - 5.0, hi = (double) ch.b + 5.0;
                    double along = nr[1] + nr[2];
                    if (along >= lo && along <= hi) {
                        double oo1 = o1, oo2 = o2;
                        o1 = ch.bottom;
                        o2 = oo1 + oo2 - ch.bottom;
                    }
                    break;
                }
            }
            if (best == null || Double.compare(o0, best[0]) < 0) best = new double[] {o0, o1, o2};
        }
        return best;
    }

    private static final class Band {
        long seed;
        int i = Integer.MIN_VALUE, j;
        List<Cave> caverns;
    }

    private static final ThreadLocal<Band> BAND = ThreadLocal.withInitial(Band::new);

    /**
     * The heights an ice cavern holds in column x z, from its lowest floor (a gallery's, under a chasm) to the top of
     * its roof, if one is there ({lo, hi}, else null): for the cave biomes, as {@code cave_biome} gives its band. Cheap:
     * the caverns near the chunk are kept a chunk at a time.
     */
    public static int[] band(World world, int x, int z) {
        Band b = BAND.get();
        long seed = world.seed();
        if (b.caverns == null || b.seed != seed || b.i != (x >> 4) || b.j != (z >> 4)) {
            b.caverns = near(world, x & ~15, z & ~15).caverns;
            b.seed = seed;
            b.i = x >> 4;
            b.j = z >> 4;
        }
        if (b.caverns.isEmpty()) return null;
        double[] o = beyond(new Near(b.caverns), x, z);
        if (o == null) return null;
        // (a gallery's floor, where `beyond` gives one, but the gallery isn't cut over the deep dark: there, the hall's)
        double lo = Math.max(o[1], darkTop(Caves.column(world, x, z)) + DARK_CLEAR);
        return o[0] < 0.0 ? new int[] {(int) Math.floor(lo - 2.0), (int) Math.ceil(o[1] + o[2] + 3.0)} : null;
    }

    /**
     * Whether block x y z lies in an ice cavern's air (its halls, chamber, galleries or grottos, within a block of
     * their floors and roofs): for the deep tier's cave biomes (deep/region.rs).
     */
    public static boolean inside(World world, int x, int y, int z) {
        double[] o = beyond(near(world, x & ~15, z & ~15), x, z);
        return o != null && o[0] < 0.0 && (double) y >= o[1] - 1.0 && (double) y <= o[1] + o[2] + 2.0;
    }

    /** The cavern's spans in column x z. */
    public static void column(World world, Near near, int x, int z, Column col, List<Span> out) {
        double fx = (double) x + 0.5, fz = (double) z + 0.5;
        long seed = world.seed();
        double ground = col.ground;
        double[] q = new double[7];
        for (Cave c : near.caverns) {
            if (fx < c.minX || fx > c.maxX || fz < c.minZ || fz > c.maxZ) continue;
            adit(seed, c, fx, fz, ground, out);
            for (double[] g : c.grottos) grotto(seed, g, x, z, fx, fz, out);
            for (double[] sh : c.shafts) shaft(seed, sh, fx, fz, ground, out);
            double[] nr = nearest(c, fx, fz, q);
            double d = nr[0], side = nr[3];
            double floor = q[2], h = q[3], w0 = q[4], room = q[5], narrow = q[6];
            double along = nr[1] + nr[2];
            // the walls wander, more in the great chamber
            double w = w0 * (1.0 + (0.18 + 0.1 * room) * Ops.perlin(seed ^ 0xCA73L, fx / 11.0, fz / 11.0));
            if (d >= w + 3.0) continue;
            double e = Math.min(d / w, 1.0);
            // the floor: a bowl, rising to the walls
            double f = floor + 2.5 * e * e + 0.8 * Ops.perlin(seed ^ 0xCA74L, fx / 7.0, fz / 7.0);
            double sideFloor = f;
            boolean inside = d < w;
            // a chasm, dropping to its gallery; the gallery under the floor either side of it
            boolean bridge = false;
            double lf = Double.NaN, lr = Double.NaN;
            Chasm ch = null;
            for (Chasm k : c.chasms) {
                if (along >= (double) k.a - 5.0 && along <= (double) k.b + 5.0) {
                    ch = k;
                    break;
                }
            }
            if (ch != null) {
                double a = ch.a, b = ch.b;
                double ends = Ops.smooth(a - 0.5, a + 0.8, along) * (1.0 - Ops.smooth(b - 0.8, b + 0.5, along));
                double width = 0.42 + 0.1 * Ops.perlin(seed ^ 0xCA75L, fx / 9.0, fz / 9.0);
                double ew = e / width;
                double inner = Math.sqrt(Math.max(1.0 - ew * ew, 0.0));
                double drop = Math.min(inner * 3.0, 1.0) * ends;
                if (drop > 0.0 && inside) f -= (f - ch.bottom - 0.5 * Ops.perlin(seed ^ 0xCA7AL, fx / 5.0, fz / 5.0)) * drop;
                if (inner > 0.0) {
                    for (double bp : ch.bridges) {
                        if (Math.abs(along - bp) * STEP < 1.6) {
                            bridge = true;
                            break;
                        }
                    }
                }
                double reach = Ops.smooth(a - 5.0, a - 2.0, along) * (1.0 - Ops.smooth(b + 2.0, b + 5.0, along));
                double gw = 0.58 * reach;
                double dark = darkTop(col) + DARK_CLEAR;
                if (e < gw && inside && ch.bottom - 1.0 >= dark) {
                    double eg = e / gw;
                    double k2 = Math.sqrt(Math.max(1.0 - eg * eg, 0.0));
                    lf = ch.bottom + 0.6 * Ops.perlin(seed ^ 0xCA7BL, fx / 6.0, fz / 6.0);
                    lr = lf + ch.height * (0.45 + 0.55 * k2);
                    add(out, lf, lr, Mode.CUT, AIR, Kind.ICE);
                }
            }
            boolean gallery = !Double.isNaN(lf);
            // the roof: a vault, highest over the middle, lumpy, more so in the great chamber
            double vault = Math.sqrt(Math.max(1.0 - e * e, 0.0));
            double roof = sideFloor + h * (0.3 + 0.7 * vault)
                    + (2.0 + 4.0 * room) * Ops.perlin(seed ^ 0xCA76L, fx / (8.0 + 8.0 * room), fz / (8.0 + 8.0 * room));
            if (inside) add(out, f, roof, Mode.CUT, AIR, Kind.ICE);
            // crevasses: slots across it up through the rock and the glacier to the sky
            boolean crevasse = false;
            if (inside && e < 0.55) {
                for (int i : c.crevasses) {
                    double off = (along - (double) i) * STEP + 1.2 * Ops.perlin(seed ^ 0xCA77L, fx / 5.0, fz / 5.0);
                    if (Math.abs(off) < 1.3) {
                        crevasse = true;
                        break;
                    }
                }
            }
            if (crevasse) add(out, roof - 1.0, ground + OVERCUT, Mode.CUT, AIR, Kind.ICE);
            // a snow drift under each shaft, where its light falls
            for (double[] sh : c.shafts) {
                double ds = Ops.hypot(fx - sh[0], fz - sh[1]);
                double cone = 2.5 - 0.45 * ds;
                if (inside && cone > 0.0) add(out, f, f + cone, Mode.FILL, Mat.of("minecraft:snow_block"), Kind.ICE);
            }
            if (inside) {
                At at = new At(x, z, fx, fz, d, w, e, side, along, f, sideFloor, roof, h, room, narrow, bridge);
                int from = out.size();
                features(seed, c, at, gallery, lf, lr, out);
                // (under a shaft, no pillar, icicle or frozen fall in its light: it falls clear to the floor)
                boolean lit = false;
                for (double[] sh : c.shafts) lit |= Ops.hypot(fx - sh[0], fz - sh[1]) < sh[2] + 1.5;
                if (lit) {
                    int k = from;
                    while (k < out.size()) {
                        Span sp = out.get(k);
                        if (sp.mode() == Mode.FILL && (sp.mat().equals(Mat.ICE_PILLAR) || sp.mat().equals(Mat.FROZEN_FALL))) out.remove(k);
                        else k++;
                    }
                }
            } else {
                glowWall(seed, d, w, along, sideFloor, sideFloor + h * 0.3 + 3.0, out);
            }
            // the sheath: the roof's and walls' rock iced over (a column inside: its floor and roof; outside: its wall)
            double lo = inside ? f - 3.0 : sideFloor - 2.0;
            double hi = inside ? roof + 3.0 : sideFloor + h * 0.3 + 4.0;
            if (gallery) add(out, lf - 2.0, lo, Mode.LINE, Mat.ICE_WALL, Kind.ICE);
            add(out, lo, hi, Mode.LINE, Mat.ICE_WALL, Kind.ICE);
        }
    }

    /** Where a column inside a cavern is, and its shape there. */
    private record At(int x, int z, double fx, double fz, double d, double w, double e, double side, double along, double f,
            double sideFloor, double roof, double h, double room, double narrow, boolean bridge) {}

    /**
     * A pillar of ice from lo up into the roof at hi, r across its middle and flaring at its foot and head, in a column
     * dist from its axis.
     */
    private static void pillar(double dist, double r, double lo, double hi, List<Span> out) {
        if (dist >= r + 2.5) return;
        double y = lo;
        while (y < hi) {
            double top = Math.min(y + 2.0, hi);
            double t = Ops.clamp((y + 1.0 - lo) / Math.max(hi - lo, 1.0), 0.0, 1.0);
            double a = Math.max(1.0 - t * 4.0, 0.0), b = Math.max(t * 4.0 - 3.0, 0.0);
            double flare = r + 2.5 * (a * a + b * b);
            if (dist < flare) add(out, y, top, Mode.FILL, Mat.ICE_PILLAR, Kind.ICE);
            y = top;
        }
    }

    private static final int[][] NINE = {{0, 0}, {1, 0}, {0, 1}, {1, 1}, {-1, 0}, {0, -1}, {-1, -1}, {1, -1}, {-1, 1}};
    private static final Mat SNOW_BLOCK = Mat.of("minecraft:snow_block");

    /** The pillars, icicles, frozen falls, ledges, bridges, curtains, lights and snow of a column inside the cavern. */
    private static void features(long seed, Cave c, At a, boolean gallery, double lf, double lr, List<Span> out) {
        double fx = a.fx(), fz = a.fz();
        // the pillars along the halls: every 4 steps or so, off the middle
        int n = c.pts.length;
        for (int k = 3; k < n - 3; k += 4) {
            double[] p = c.pts[k];
            if (unit(seed, k, 0, 0xCA80L) > 0.8 || p[5] > 0.3 || p[6] > 0.1) continue;
            double nx = p[1] - c.pts[k + 1][1], nz = c.pts[k + 1][0] - p[0];
            double nl = Math.max(Ops.hypot(nx, nz), 1e-9);
            double off = (unit(seed, k, 1, 0xCA81L) - 0.5) * 1.2 * p[4];
            double px = p[0] + nx / nl * off, pz = p[1] + nz / nl * off;
            double r = 2.5 + 2.5 * unit(seed, k, 2, 0xCA82L);
            pillar(Ops.hypot(fx - px, fz - pz), r, a.f(), a.roof() + 1.0, out);
        }
        // the great chamber's forest: a jittered lattice 14 apart, up to half its cells a pillar, 3 to 9 across
        if (a.room() > 0.2) {
            int gi = (int) Math.floor(fx / 14.0), gj = (int) Math.floor(fz / 14.0);
            for (int[] dd : NINE) {
                int ci = gi + dd[0], cj = gj + dd[1];
                if (hash(seed ^ 0xCA8EL, ci, 0, cj) > 0.1 + 0.4 * a.room()) continue;
                double cx = (double) ci * 14.0 + 3.0 + 8.0 * hash(seed ^ 0xCA8FL, ci, 1, cj);
                double cz = (double) cj * 14.0 + 3.0 + 8.0 * hash(seed ^ 0xCA8FL, ci, 2, cj);
                double hh = hash(seed ^ 0xCA8FL, ci, 3, cj);
                double r = 1.5 + 3.0 * (hh * hh);
                pillar(Ops.hypot(fx - cx, fz - cz), r, a.f(), a.roof() + 1.0, out);
            }
        }
        // icicles: from the roof, on a 5-block lattice, the great ones under the high vault
        {
            int gi = (int) Math.floor(fx / 5.0), gj = (int) Math.floor(fz / 5.0);
            for (int[] dd : NINE) {
                int ci = gi + dd[0], cj = gj + dd[1];
                double k = hash(seed ^ 0xCA83L, ci, 0, cj) / 0.45 * 0.25;
                if (k > 0.25) continue;
                double cx = (double) ci * 5.0 + 1.0 + 3.0 * hash(seed ^ 0xCA84L, ci, 1, cj);
                double cz = (double) cj * 5.0 + 1.0 + 3.0 * hash(seed ^ 0xCA85L, ci, 2, cj);
                double dist = Ops.hypot(fx - cx, fz - cz);
                double base = 1.2 + (1.2 + 1.3 * a.room()) * (k / 0.25);
                if (dist < base) {
                    double kk = k / 0.25;
                    double len = (2.0 + (a.h() * 0.4) * (kk * kk * kk)) * (1.0 - dist / base);
                    len = Math.min(len, a.roof() - a.sideFloor() - 4.0);
                    add(out, a.roof() - len, a.roof() + 1.0, Mode.FILL, Mat.ICE_PILLAR, Kind.ICE);
                }
            }
        }
        // frozen falls: down one wall, every 9 steps or so, 5 wide, thickening to the floor (bigger in the chamber)
        double fallK = Ops.round(a.along() / 9.0) * 9.0 + 3.0;
        double fallSide = hash(seed ^ 0xCA86L, (int) fallK, 0, 0) < 0.5 ? 1.0 : -1.0;
        double span = 3.0 + 4.0 * a.room();
        if (Math.abs(a.along() - fallK) * STEP < span && a.side() == fallSide && fallK < (double) (n - 3)) {
            double thick = (1.5 + 3.5 * Math.max(a.room(), 0.3)) * (1.0 - Math.abs(a.along() - fallK) * STEP / span) + 1.0;
            double reach = a.w() - a.d();
            if (reach < thick) {
                double t = 1.0 - reach / thick;
                double top = a.sideFloor() + a.h() * 0.3 * t + a.h() * 0.7 * t * t;
                add(out, a.f(), Math.min(a.roof(), Math.max(top, a.f() + 3.0)) + 1.0, Mode.FILL, Mat.FROZEN_FALL, Kind.ICE);
            }
        }
        // the narrows: curtains of ice from both walls, a passage 6 wide left between
        if (a.narrow() > 0.3 && a.e() > 0.55) add(out, a.f(), a.roof() + 1.0, Mode.FILL, Mat.FROZEN_FALL, Kind.ICE);
        // ledges along the walls, a third of the way up, where the noise says
        double ledge = Ops.perlin(seed ^ 0xCA87L, a.along() / 3.0, a.side() * 5.0);
        if (a.e() > 0.78 && ledge > 0.15 && a.narrow() < 0.1) {
            double y = a.sideFloor() + a.h() * (0.3 + 0.1 * Ops.perlin(seed ^ 0xCA88L, fx / 9.0, fz / 9.0));
            add(out, y, y + 1.0, Mode.FILL, Mat.of("minecraft:packed_ice"), Kind.ICE);
            add(out, y + 1.0, y + 2.0, Mode.FILL, SNOW_BLOCK, Kind.ICE);
        }
        // a bridge: blue ice under packed ice, snow on it, at the floor either side
        if (a.bridge()) {
            add(out, a.sideFloor() - 2.0, a.sideFloor() - 1.0, Mode.FILL, Mat.of("minecraft:blue_ice"), Kind.ICE);
            add(out, a.sideFloor() - 1.0, a.sideFloor(), Mode.FILL, Mat.of("minecraft:packed_ice"), Kind.ICE);
            add(out, a.sideFloor(), a.sideFloor() + 1.0, Mode.FILL, Mat.of("minecraft:snow[layers=2]"), Kind.ICE);
        }
        // the roof's accents: broad patches of blue ice in the packed ice
        double g = Ops.perlin(seed ^ 0xCA90L, fx / 10.0, fz / 10.0);
        double r0 = Math.floor(a.roof());
        if (g > 0.15) add(out, r0, r0 + 2.0, Mode.LINE, Mat.of("minecraft:blue_ice"), Kind.ICE);
        // the gallery under a chasm: a packed-ice floor, its roof hung with icicles
        if (gallery) {
            add(out, lf - 1.0, lf, Mode.LINE, Mat.of("minecraft:packed_ice"), Kind.ICE);
            if (hash(seed ^ 0xCA92L, a.x(), 0, a.z()) < 0.18 && lr < a.f() - 1.0) {
                double len = 1.0 + 3.0 * hash(seed ^ 0xCA93L, a.x(), 0, a.z());
                add(out, lr - len, lr + 1.0, Mode.FILL, Mat.ICE_PILLAR, Kind.ICE);
            }
        }
        // the snow floor, drifted
        add(out, a.f() - 1.0, a.f(), Mode.LINE, SNOW_BLOCK, Kind.ICE);
        if (Ops.perlin(seed ^ 0xCA8BL, fx / 6.0, fz / 6.0) > -0.1) {
            String layers = Ops.perlin(seed ^ 0xCA8CL, fx / 3.0, fz / 3.0) > 0.3 ? "minecraft:snow[layers=3]" : "minecraft:snow[layers=1]";
            add(out, a.f(), a.f() + 1.0, Mode.FILL, Mat.of(layers), Kind.ICE);
        }
    }

    /** A wall's accents, in a column just outside a cavern's (or grotto's) wall: broad patches of blue ice up its face. */
    private static void glowWall(long seed, double d, double w, double along, double lo, double hi, List<Span> out) {
        double depth = d - w;
        if (depth >= 2.2) return;
        double y = Math.floor(lo);
        while (y < hi) {
            double g = Ops.perlin(seed ^ 0xCA91L, along * STEP / 12.0, y / 8.0);
            if (g > 0.1 && depth < 1.1) add(out, y, y + 2.0, Mode.LINE, Mat.of("minecraft:blue_ice"), Kind.ICE);
            y += 2.0;
        }
    }

    /**
     * A daylight shaft's spans in a column: a throat straight down from the sky to under the cavern's roof, its rock
     * lined with ice; a funnel round its top, a snow lip.
     */
    private static void shaft(long seed, double[] sh, double fx, double fz, double ground, List<Span> out) {
        double sx = sh[0], sz = sh[1], r = sh[2], floor = sh[3];
        double d = Ops.hypot(fx - sx, fz - sz) * (1.0 + 0.1 * Ops.perlin(seed ^ 0xCA99L, fx / 4.0, fz / 4.0));
        double rim = r + 3.0;
        if (d >= rim + 1.5) return;
        if (d < r) {
            add(out, floor + 2.0, ground + OVERCUT, Mode.CUT, AIR, Kind.ICE);
        } else if (d < rim) {
            double t = (d - r) / 3.0;
            double top = ground - 3.0 * (1.0 - t);
            add(out, top, ground + OVERCUT, Mode.CUT, AIR, Kind.ICE);
            add(out, top - 1.0, top, Mode.LINE, SNOW_BLOCK, Kind.ICE);
        }
        if (d >= r && d < r + 1.6) add(out, floor + 2.0, ground - 2.0, Mode.LINE, Mat.ICE_WALL, Kind.ICE);
    }

    /** A grotto's spans in a column: a dome off the wall, its floor snow, its walls iced and glowing. */
    private static void grotto(long seed, double[] g, int x, int z, double fx, double fz, List<Span> out) {
        double gx = g[0], gz = g[1], gf = g[2], r = g[3];
        double dg = Ops.hypot(fx - gx, fz - gz) * (1.0 + 0.12 * Ops.perlin(seed ^ 0xCA94L, fx / 6.0, fz / 6.0));
        if (dg >= r + 2.5) return;
        double dr = dg / r;
        double k = Math.sqrt(Math.max(1.0 - dr * dr, 0.0));
        double floor = gf + 2.0 * (1.0 - k);
        double roof = gf + r * 1.1 * k;
        if (dg < r) {
            add(out, floor, roof, Mode.CUT, AIR, Kind.ICE);
            double r0 = Math.floor(roof);
            if (Ops.perlin(seed ^ 0xCA95L, fx / 5.0, fz / 5.0) > 0.1) add(out, r0, r0 + 2.0, Mode.LINE, Mat.of("minecraft:blue_ice"), Kind.ICE);
            if (hash(seed ^ 0xCA96L, x, 0, z) < 0.12 && roof - floor > 5.0) {
                double len = 1.0 + (roof - floor) * 0.4 * hash(seed ^ 0xCA97L, x, 0, z);
                add(out, roof - len, roof + 1.0, Mode.FILL, Mat.ICE_PILLAR, Kind.ICE);
            }
            add(out, floor - 1.0, floor, Mode.LINE, SNOW_BLOCK, Kind.ICE);
        } else {
            glowWall(seed, dg, r, (fx + fz) / STEP, gf, gf + r * 0.5, out);
        }
        add(out, floor - 2.0, roof + 3.0, Mode.LINE, Mat.ICE_WALL, Kind.ICE);
    }

    /**
     * The way in: a passage from the cavern's first point back up the valley, climbing a block in 1.7 until it comes
     * out on the hillside.
     */
    private static void adit(long seed, Cave c, double fx, double fz, double ground, List<Span> out) {
        double[] p = c.pts[0];
        double dx = fx - p[0], dz = fz - p[1];
        double ax = c.aditX, az = c.aditZ;
        double along = dx * ax + dz * az;
        double across = Math.abs(-dx * az + dz * ax);
        if (along < 0.0 || along > c.aditLen) return;
        double half = 2.6 + 0.6 * Ops.perlin(seed ^ 0xCA8DL, fx / 6.0, fz / 6.0);
        if (across >= half + 2.0) return;
        double floor = p[2] + along / 1.7;
        double ah = across / half;
        double k = Math.sqrt(Math.max(1.0 - ah * ah, 0.0));
        double roof = floor + 3.0 + 2.5 * k;
        if (across < half) {
            // (out past the ground where it comes out: its mouth)
            double top = roof > ground - 1.0 ? Math.max(roof, ground + OVERCUT) : roof;
            add(out, floor, top, Mode.CUT, AIR, Kind.ICE);
            add(out, floor - 1.0, floor, Mode.LINE, SNOW_BLOCK, Kind.ICE);
        }
        add(out, floor - 2.0, roof + 2.0, Mode.LINE, Mat.ICE_WALL, Kind.ICE);
    }

    private static final String[] DOWN = {
        "minecraft:pointed_dripstone[vertical_direction=down,thickness=base]",
        "minecraft:pointed_dripstone[vertical_direction=down,thickness=frustum]",
        "minecraft:pointed_dripstone[vertical_direction=down,thickness=tip]",
    };

    /**
     * Pointed dripstone where the rock shows through the caverns' ice: hanging from bare stone in their roofs, and now
     * and then rising from bare stone underfoot.
     */
    public static void decorate(World world, int x0, int z0, Look look, List<Placed> plan) {
        Near near = near(world, x0, z0);
        if (near.caverns.isEmpty()) return;
        long seed = world.seed();
        for (int dz = 0; dz < 16; dz++) {
            for (int dx = 0; dx < 16; dx++) {
                int x = x0 + dx, z = z0 + dz;
                double[] o = beyond(near, x, z);
                if (o == null || o[0] > 0.0) continue;
                int lo = (int) o[1] - 2, hi = (int) (o[1] + o[2]) + 8;
                for (int y = lo; y < hi; y++) {
                    if (look.at(x, y, z) != Cell.SOLID) continue;
                    double u = hash(seed ^ 0xCA98L, x, y, z);
                    if (look.at(x, y - 1, z) == Cell.AIR && u < 0.35) {
                        // (1 to 3 long, as far as the air goes)
                        int len = 1 + (int) (u * 8.0) % 3;
                        while (len > 1) {
                            boolean blocked = false;
                            for (int t = 1; t <= len; t++) {
                                if (look.at(x, y - t, z) != Cell.AIR) {
                                    blocked = true;
                                    break;
                                }
                            }
                            if (!blocked) break;
                            len--;
                        }
                        int from = len == 3 ? 0 : len == 2 ? 1 : 2;
                        for (int t = 0; from + t < 3; t++) plan.add(new Placed(x, y - 1 - t, z, DOWN[from + t]));
                    } else if (look.at(x, y + 1, z) == Cell.AIR && u < 0.06) {
                        plan.add(new Placed(x, y + 1, z, "minecraft:pointed_dripstone[vertical_direction=up,thickness=tip]"));
                    }
                }
            }
        }
    }

    public static void sitesNear(World world, int x, int z, int r, List<Site> out) {
        List<Cave> all = new ArrayList<>(near(world, x - r, z - r).caverns);
        all.addAll(near(world, x + r - 16, z + r - 16).caverns);
        for (Cave c : all) {
            double lo = Double.MAX_VALUE;
            for (Chasm ch : c.chasms) lo = Math.min(lo, ch.bottom);
            for (double[] p : c.pts) lo = Math.min(lo, p[2]);
            lo -= 4.0;
            double hi = -Double.MAX_VALUE;
            for (double[] p : c.pts) hi = Math.max(hi, p[2] + p[3]);
            hi += 8.0;
            Site site = new Site(Kind.ICE, (int) c.minX, (int) lo, (int) c.minZ, (int) c.maxX, (int) hi, (int) c.maxZ);
            if (!out.contains(site)) out.add(site);
        }
    }

    /** The crevasses and the way in, for Wilds: openings to the sky. */
    public static void sense(World world, int x, int z, int r, Sense sense) {
        for (Cave c : near(world, x - 8, z - 8).caverns) {
            for (double[] sh : c.shafts) {
                if (Ops.hypot(sh[0] - (double) x, sh[1] - (double) z) <= (double) r) {
                    float g = Caves.column(world, (int) sh[0], (int) sh[1]).ground;
                    sense.openings.add(new Caves.Opening((float) sh[0], g, (float) sh[1], (float) sh[2], 0.0f, 1.0f, 0.0f));
                }
            }
            for (int i : c.crevasses) {
                double[] p = c.pts[i];
                if (Ops.hypot(p[0] - (double) x, p[1] - (double) z) <= (double) r) {
                    float g = Caves.column(world, (int) p[0], (int) p[1]).ground;
                    sense.openings.add(new Caves.Opening((float) p[0], g, (float) p[1], 3.0f, 0.0f, 1.0f, 0.0f));
                }
            }
        }
    }

    /** Every cavern whose cell lies within r of x z (the preview's tour and the tests). */
    public static List<Cave> cavernsNear(World world, int x, int z, int r) {
        List<Cave> v = new ArrayList<>();
        for (int j = Math.floorDiv(z - r, CELL); j <= Math.floorDiv(z + r, CELL); j++) {
            for (int i = Math.floorDiv(x - r, CELL); i <= Math.floorDiv(x + r, CELL); i++) {
                Cave c = cavernIn(world, i, j);
                if (c != null) v.add(c);
            }
        }
        return v;
    }
}
