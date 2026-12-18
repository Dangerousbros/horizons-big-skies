package horizons.ranges.map;

import static horizons.ranges.map.Ops.fbm;
import static horizons.ranges.map.Ops.smooth;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Supplier;

/**
 * Port of continents/peaks.rs: a few landmark summits raised over the ranges (horns and pyramids), and volcanoes
 * (inland cones and volcanic islands), each with its crater.
 *
 * <p>Sites sit on cells of the map, each cell's chosen once from the land without landforms (the map's height and
 * climate, {@code World.seaClimate}) and kept (a thread's own cache in front of one shared by every thread, as the
 * Rust). A peak is laid on the column after everything else (World.columnMap), never on a stream's ground nor a still
 * water's, and its summit stays under TOP.
 */
public final class Peaks {
    private Peaks() {}

    private static final double TAU = 2.0 * Math.PI;

    /**
     * Horns: the cell (blocks), the least map height of the cell's highest ground, the share of cells that may hold
     * one, the rise (least, most), a face's reach and a ridge's (Rust HORN, its tuple flattened).
     */
    public static final double[] HORN = {2048.0, 108.0, 0.6, 55.0, 80.0, 52.0, 150.0};
    /** Pyramids: as HORN, on a coarser grid. */
    public static final double[] PYRAMID = {4096.0, 124.0, 0.9, 75.0, 105.0, 105.0, 270.0};
    /** Inland volcanoes: the cell, the map height range of the site (2), the share, the rise (2), the cone's reach (2). */
    public static final double[] VOLCANO = {4096.0, 20.0, 130.0, 0.75, 105.0, 140.0, 170.0, 220.0};
    /** Volcanic islands: the cell, the greatest map height, the share, the summit over the sea (2), the reach (2). */
    public static final double[] ISLAND = {4096.0, -12.0, 0.45, 85.0, 115.0, 150.0, 185.0};
    /** The highest a summit stands (y). */
    public static final double TOP = 312.0;
    static final double LAVA_DEEP = 3.0;
    static final int BOWL = 4;
    static final int CLEAR = 16;
    static final double HORN_FALL = 50.0;
    static final double HORN_SHOW = 110.0;
    /** The cells lie on the tiles' grid: half a tile. */
    static final double HALF = Tile.SIZE / 2.0;

    static long cellIndex(double p, double cell) {
        return (long) Math.floor((p + HALF) / cell);
    }

    static double origin(long i, double cell) {
        return (double) i * cell - HALF;
    }

    public enum Kind { HORN, PYRAMID, VOLCANO, ISLAND }

    /**
     * A peak: its kind, its middle (map), its rise (blocks over the ground, or for a volcano its summit's y), its
     * reach; a horn's or pyramid's faces, turn and ridge; a volcano's foot, crater radius and depth, and its lava's
     * level ({@code lava} NaN for Rust's None).
     */
    public record Peak(Kind kind, double x, double z, double rise, double reach, int faces, double turn, double ridge,
            double foot, double crater, double depth, double lava) {
        public boolean hasLava() {
            return !Double.isNaN(lava);
        }
    }

    /** Where in a volcano a column lies (peaks.rs `At`); {@code lava} is NaN for Rust's None. Immutable. */
    public record At(float t, boolean crater, float lava) {
        public static final At NONE = new At(1.0f, false, Float.NaN);

        public boolean hasLava() {
            return !Float.isNaN(lava);
        }
    }

    static double unit(long seed, long i, long j, long salt) {
        return (double) (Ops.mix4(seed ^ 0x9EA5L, i, j, salt) >>> 11) / (double) (1L << 53);
    }

    // ---- the sites, chosen once ------------------------------------------------------------------------------------

    private record Key(long seed, int grid, long i, long j) {}

    /** Rust's Some(None) in the shared map: a cell chosen, with no peak. */
    private static final Object NO_PEAK = new Object();
    private static final ConcurrentHashMap<Key, Object> SHARED = new ConcurrentHashMap<>();

    /** A thread's own direct-mapped cache in front of SHARED (Rust's thread-local SITES). */
    private static final class Local {
        static final int SLOTS = 512;
        final long[] seed = new long[SLOTS], i = new long[SLOTS], j = new long[SLOTS];
        final int[] grid = new int[SLOTS];
        final Object[] val = new Object[SLOTS];
    }

    private static final ThreadLocal<Local> LOCAL = ThreadLocal.withInitial(Local::new);

    /** The peak of a cell of a grid (0 horns, 1 pyramids, 2 volcanoes, 3 islands), or null; chosen once. */
    static Peak site(World world, int grid, long i, long j) {
        long seed = world.seed();
        Local l = LOCAL.get();
        int slot = (int) ((i * 0x9E3779B97F4A7C15L ^ j * 0xC2B2AE3D27D4EB4FL ^ grid * 0x165667B19E3779F9L ^ seed) >>> 55)
                & (Local.SLOTS - 1);
        Object v = l.val[slot];
        if (v != null && l.seed[slot] == seed && l.grid[slot] == grid && l.i[slot] == i && l.j[slot] == j)
            return v == NO_PEAK ? null : (Peak) v;
        Key key = new Key(seed, grid, i, j);
        Object shared = SHARED.get(key);
        if (shared == null) {
            // (the pack's reader reads only built tiles: it never chooses a site, only finds one made)
            if (World.readingOnly()) return null;
            long missed = World.misses();
            Peak p = choose(world, grid, i, j);
            // (a site read past an unbuilt tile isn't the map's: not kept)
            if (World.misses() != missed) return p;
            if (SHARED.size() > 50_000) SHARED.clear();
            shared = p == null ? NO_PEAK : p;
            SHARED.put(key, shared);
        }
        l.seed[slot] = seed;
        l.grid[slot] = grid;
        l.i[slot] = i;
        l.j[slot] = j;
        l.val[slot] = shared;
        return shared == NO_PEAK ? null : (Peak) shared;
    }

    private static Peak choose(World world, int grid, long i, long j) {
        return switch (grid) {
            case 0, 1 -> findSummit(world, grid, i, j);
            case 2 -> findVolcano(world, i, j);
            default -> findIsland(world, i, j);
        };
    }

    /** The map height (over the sea) and temperature at a map point: out = {hs, t}; false where none. */
    private static boolean land(World world, double x, double z, double[] out) {
        double[] tc = new double[2];
        if (!world.seaClimate(x, z, tc)) return false;
        out[0] = tc[1];
        out[1] = tc[0];
        return true;
    }

    private static final double[] CLIMB_X = {1.0, -1.0, 0.0, 0.0, 0.7, -0.7, 0.7, -0.7};
    private static final double[] CLIMB_Z = {0.0, 0.0, 1.0, -1.0, 0.7, 0.7, -0.7, -0.7};

    /** The highest ground of a cell's middle part: a coarse search, then a climb. out = {x, z, h}. */
    private static boolean highest(World world, double cell, long i, long j, double[] out) {
        double x0 = origin(i, cell), z0 = origin(j, cell);
        boolean found = false;
        double bx = 0, bz = 0, bh = 0;
        double[] lh = new double[2];
        for (int b = 0; b < 7; b++)
            for (int a = 0; a < 7; a++) {
                double x = x0 + cell * (0.15 + 0.7 * (double) a / 6.0), z = z0 + cell * (0.15 + 0.7 * (double) b / 6.0);
                if (land(world, x, z, lh) && (!found || lh[0] > bh)) {
                    found = true;
                    bx = x;
                    bz = z;
                    bh = lh[0];
                }
            }
        if (!found) return false;
        double x = bx, z = bz, h = bh;
        double step = cell / 14.0;
        while (step > 8.0) {
            boolean moved = false;
            for (int k = 0; k < 8; k++) {
                double nx = x + CLIMB_X[k] * step, nz = z + CLIMB_Z[k] * step;
                boolean inside = nx >= x0 + 0.1 * cell && nx < x0 + 0.9 * cell && nz >= z0 + 0.1 * cell
                        && nz < z0 + 0.9 * cell;
                if (inside && land(world, nx, nz, lh) && lh[0] > h) {
                    x = nx;
                    z = nz;
                    h = lh[0];
                    moved = true;
                }
            }
            if (!moved) step *= 0.5;
        }
        out[0] = x;
        out[1] = z;
        out[2] = h;
        return true;
    }

    private static Peak findSummit(World world, int grid, long i, long j) {
        long seed = world.seed();
        double[] P = grid == 0 ? HORN : PYRAMID;
        double cell = P[0], least = P[1], share = P[2], rise0 = P[3], rise1 = P[4], face = P[5], ridge = P[6];
        if (unit(seed, i, j, (long) grid * 16) > share) return null;
        double[] hi = new double[3];
        if (!highest(world, cell, i, j, hi)) return null;
        double x = hi[0], z = hi[1], h = hi[2];
        if (h < least) return null;
        double[] lh = new double[2];
        if (grid == 1) {
            for (int k = 0; k < 12; k++) {
                double a = TAU * (double) k / 12.0;
                if (!land(world, x + 1.4 * ridge * Math.cos(a), z + 1.4 * ridge * Math.sin(a), lh)) return null;
                if (lh[0] > h - 10.0) return null;
            }
        }
        double fall = Double.POSITIVE_INFINITY;
        if (grid == 0) {
            double hg = world.baseAtMap(x, z).ground;
            double sum = 0.0;
            int low = 0;
            for (int k = 0; k < 12; k++) {
                double a = TAU * (double) k / 12.0;
                double hx = world.baseAtMap(x + 1.2 * ridge * Math.cos(a), z + 1.2 * ridge * Math.sin(a)).ground;
                sum += hx;
                if (hg - hx >= 0.7 * HORN_FALL) low++;
            }
            if (hg - sum / 12.0 < HORN_FALL || low < 9) return null;
            fall = hg - sum / 12.0;
        }
        if (grid == 0 && site(world, 1, cellIndex(x, PYRAMID[0]), cellIndex(z, PYRAMID[0])) != null) return null;
        double ground = world.baseAtMap(x, z).ground;
        long g16 = (long) grid * 16;
        double want = rise0 + (rise1 - rise0) * unit(seed, i, j, g16 + 1);
        double rise = Math.min(want, TOP - 9.0 - ground);
        if (rise < 0.35 * want || rise + fall < HORN_SHOW) return null;
        int faces = grid == 1 ? 4 : unit(seed, i, j, g16 + 2) < 0.5 ? 3 : 4;
        return new Peak(grid == 0 ? Kind.HORN : Kind.PYRAMID, x, z, rise, face * (0.9 + 0.25 * unit(seed, i, j, g16 + 3)),
                faces, TAU * unit(seed, i, j, g16 + 4), ridge * (0.85 + 0.3 * unit(seed, i, j, g16 + 5)), ground, 0.0,
                want * (grid == 1 ? 0.42 : 0.5), Double.NaN);
    }

    private static Peak findVolcano(World world, long i, long j) {
        long seed = world.seed();
        double cell = VOLCANO[0], lo = VOLCANO[1], hi = VOLCANO[2], share = VOLCANO[3];
        if (unit(seed, i, j, 40) > share) return null;
        double r = VOLCANO[6] + (VOLCANO[7] - VOLCANO[6]) * unit(seed, i, j, 41);
        double[] ring = new double[12];
        for (long t = 0; t < 10; t++) {
            double x = origin(i, cell) + (0.2 + 0.6 * unit(seed, i, j, 60 + 2 * t)) * cell;
            double z = origin(j, cell) + (0.2 + 0.6 * unit(seed, i, j, 61 + 2 * t)) * cell;
            Column c = world.baseAtMap(x, z);
            double h = (double) c.ground - 63.0;
            if (!(h >= lo && h < hi) || c.water > Column.DRY || c.toWater < (float) (r * 0.9) || c.toSea < (float) (r * 1.3))
                continue;
            int n = 0;
            for (int k = 0; k < 12; k++) {
                double a = TAU * (double) k / 12.0;
                Column q = world.baseAtMap(x + r * Math.cos(a), z + r * Math.sin(a));
                if (q.water > Column.DRY) break;
                ring[n++] = q.ground;
            }
            if (n < 12) continue;
            double min = Double.POSITIVE_INFINITY, max = Double.NEGATIVE_INFINITY;
            for (double g : ring) {
                min = Math.min(min, g);
                max = Math.max(max, g);
            }
            if (max - min > 60.0 || nearHot(world, x, z, r)) continue;
            double sum = 0.0;
            for (double g : ring) sum += g;
            double foot = sum / 12.0;
            double summit = Math.min(foot + VOLCANO[4] + (VOLCANO[5] - VOLCANO[4]) * unit(seed, i, j, 42), TOP - 4.0);
            return volcano(seed, Kind.VOLCANO, i, j, x, z, summit, r, foot, c.temperature);
        }
        return null;
    }

    private static Peak findIsland(World world, long i, long j) {
        long seed = world.seed();
        double cell = ISLAND[0], deep = ISLAND[1], share = ISLAND[2];
        if (unit(seed, i, j, 80) > share) return null;
        double r = ISLAND[5] + (ISLAND[6] - ISLAND[5]) * unit(seed, i, j, 81);
        double[] lh = new double[2];
        for (long t = 0; t < 8; t++) {
            double x = origin(i, cell) + (0.2 + 0.6 * unit(seed, i, j, 90 + 2 * t)) * cell;
            double z = origin(j, cell) + (0.2 + 0.6 * unit(seed, i, j, 91 + 2 * t)) * cell;
            if (!land(world, x, z, lh)) continue;
            double h = lh[0], temp = lh[1];
            if (h > deep) continue;
            boolean open = true;
            for (int k = 0; k < 8 && open; k++) {
                double a = TAU * (double) k / 8.0;
                open = land(world, x + 2.0 * r * Math.cos(a), z + 2.0 * r * Math.sin(a), lh) && lh[0] < deep * 0.5;
            }
            if (!open) continue;
            double summit = 63.0 + ISLAND[3] + (ISLAND[4] - ISLAND[3]) * unit(seed, i, j, 82);
            double foot = Ops.clamp(63.0 + h, 20.0, 50.0);
            return volcano(seed, Kind.ISLAND, i, j, x, z, summit, r, foot, temp);
        }
        return null;
    }

    private static Peak volcano(long seed, Kind kind, long i, long j, double x, double z, double summit, double r,
            double foot, double temp) {
        double crater = r * (0.11 + 0.04 * unit(seed, i, j, 120));
        double depth = 13.0 + 8.0 * unit(seed, i, j, 121);
        boolean active = unit(seed, i, j, 122) < (temp < -0.3 ? 0.25 : 0.7);
        double floor = rim(summit, r, foot, crater) - depth;
        return new Peak(kind, x, z, summit, r, 0, TAU * unit(seed, i, j, 123), 0.0, foot, crater, depth,
                active ? Math.ceil(floor) + LAVA_DEEP : Double.NaN);
    }

    /** A volcano's cone at a distance d from its middle (y), without the crater. */
    static double cone(double summit, double r, double foot, double d) {
        double t = Ops.clamp(d / r, 0.0, 1.0);
        return foot + (summit - foot) * Math.pow(1.0 - t, 1.8);
    }

    /** A volcano's crater rim (y). */
    public static double rimOf(Peak p) {
        return rim(p.rise, p.reach, p.foot, p.crater);
    }

    static double rim(double summit, double r, double foot, double crater) {
        return cone(summit, r, foot, crater);
    }

    private static final ThreadLocal<boolean[]> WITHOUT = ThreadLocal.withInitial(() -> new boolean[1]);

    /** Runs {@code f} on the land without the peaks (the geothermal sites are found so, and the peaks keep clear). */
    public static <R> R without(Supplier<R> f) {
        boolean[] w = WITHOUT.get();
        boolean was = w[0];
        w[0] = true;
        try {
            return f.get();
        } finally {
            w[0] = was;
        }
    }

    static boolean withoutOn() {
        return WITHOUT.get()[0];
    }

    /** Whether a geothermal site lies within {@code reach} of map point x z (its own radius added). */
    private static boolean nearHot(World world, double x, double z, double reach) {
        double[] w = world.unwarp(x, z);
        double wx = w[0], wz = w[1];
        double cell = Geothermal.CELL;
        int n = (int) Math.ceil((reach + 200.0) / cell);
        int ci = (int) Math.floor(wx / cell), cj = (int) Math.floor(wz / cell);
        for (int j = cj - n; j <= cj + n; j++)
            for (int i = ci - n; i <= ci + n; i++) {
                Geothermal.Site s = Geothermal.site(world, i, j);
                if (s != null && Ops.hypot(s.x - wx, s.z - wz) < reach + s.r * 1.4 + 40.0) return true;
            }
        return false;
    }

    private static final boolean ON;

    static {
        String v = System.getenv("RANGES_PEAKS");
        ON = v == null || !v.trim().equals("off");
    }

    /** Whether the peaks are on: {@code RANGES_PEAKS=off} turns them off. */
    public static boolean on() {
        return ON;
    }

    private static final int[] GRIDS = {0, 1, 2, 3};
    private static final double[] CELLS = {HORN[0], PYRAMID[0], VOLCANO[0], ISLAND[0]};

    /** The peaks whose reach may touch map point px pz: each grid's own cell's. */
    public static List<Peak> near(World world, double px, double pz) {
        Peak[] buf = new Peak[4];
        int n = nearInto(world, px, pz, buf);
        List<Peak> out = new ArrayList<>(n);
        for (int k = 0; k < n; k++) out.add(buf[k]);
        return out;
    }

    /** {@link #near} into {@code out} (4 long at least); how many. */
    static int nearInto(World world, double px, double pz, Peak[] out) {
        int n = 0;
        for (int g = 0; g < 4; g++) {
            double cell = CELLS[g];
            Peak p = site(world, GRIDS[g], cellIndex(px, cell), cellIndex(pz, cell));
            if (p != null && Ops.hypot(p.x - px, p.z - pz) < Math.max(p.reach, p.ridge) * 1.15) out[n++] = p;
        }
        return n;
    }

    /**
     * What a peak does to a column: horns and pyramids raise the ground by {@code add}; a volcano sets it to
     * {@code setY} (NaN for none) blended with the land at its foot by {@code setW}, and tells where in it the column
     * lies ({@code volcano}, null for none).
     */
    public static final class Shape {
        public double add, setY = Double.NaN, setW;
        public At volcano;
    }

    /** A horn's or a pyramid's rise at map point px pz. */
    static double summitRise(long seed, Peak p, double px, double pz) {
        double dx = px - p.x, dz = pz - p.z;
        double d = Ops.hypot(dx, dz);
        double n = p.faces;
        double a = Math.atan2(dz, dx) - p.turn;
        double sector = TAU / n;
        double off = Math.abs(Ops.remEuclid(a, sector) - sector / 2.0);
        off = sector / 2.0 - off;
        double width = 0.16 + 0.12 * Math.min(d / p.ridge, 1.0);
        double ow = off / width;
        double q = Math.exp(-(ow * ow));
        double reach = p.reach + (p.ridge - p.reach) * q;
        double t = Math.min(d / reach, 1.0);
        if (d >= p.ridge) return 0.0;
        double power = p.kind == Kind.PYRAMID ? 1.45 : 1.7;
        double h = p.rise * Math.pow(1.0 - t, power);
        double t2 = d / p.ridge;
        double cut = p.depth;
        double face = (1.0 - q) * smooth(0.04, 0.3, t2) * (1.0 - smooth(0.55, 1.0, t2));
        h -= cut * face;
        double n2 = fbm(seed ^ 0x1ED6L, px, pz, 9.0, 2);
        double step = 4.0 + 1.5 * n2;
        double hs = h / step;
        double frac = hs - (hs < 0.0 ? Math.ceil(hs) : Math.floor(hs));
        h -= step * 0.45 * smooth(0.55, 0.95, frac) * (1.0 - q) * smooth(0.0, 0.25, t);
        h += 1.2 * fbm(seed ^ 0x1ED7L, px, pz, 6.0, 2) * smooth(0.02, 0.2, t);
        return h;
    }

    /** The peaks' shape at map point px pz; null where none. */
    public static Shape shape(World world, double px, double pz) {
        if (!on() || withoutOn()) return null;
        long seed = world.seed();
        Peak[] buf = new Peak[4];
        int n = nearInto(world, px, pz, buf);
        if (n == 0) return null;
        Shape out = null;
        double[] y = new double[1];
        for (int k = 0; k < n; k++) {
            Peak p = buf[k];
            switch (p.kind) {
                case HORN, PYRAMID -> {
                    double h = summitRise(seed, p, px, pz);
                    if (h != 0.0) {
                        if (out == null) out = new Shape();
                        out.add += h;
                    }
                }
                case ISLAND -> {}
                case VOLCANO -> {
                    double d = Ops.hypot(px - p.x, pz - p.z);
                    if (d >= p.reach) continue;
                    At at = volcanoAt(seed, p, px, pz, d, y);
                    if (out == null) out = new Shape();
                    out.setY = y[0];
                    out.setW = 1.0 - smooth(0.82, 1.0, d / p.reach);
                    out.volcano = at;
                }
            }
        }
        return out;
    }

    private static double v(long seed, Peak p, long k) {
        return (double) (Ops.mix4(seed, Double.doubleToRawLongBits(p.x), Double.doubleToRawLongBits(p.z), 0x7015L + k) >>> 11)
                / (double) (1L << 53);
    }

    /** A volcano's ground at map point px pz, d from its middle (inside its reach): y[0], and where in it that is. */
    static At volcanoAt(long seed, Peak p, double px, double pz, double d, double[] yOut) {
        double rimY = rim(p.rise, p.reach, p.foot, p.crater);
        boolean crater = d < p.crater;
        double t = d / p.reach;
        long ks = Ops.mix4(seed, Double.doubleToRawLongBits(p.x), Double.doubleToRawLongBits(p.z), 0x7016L);
        double a = Math.atan2(pz - p.z, px - p.x);
        double ca = Math.cos(a), sa = Math.sin(a);
        double lean = Math.cos(a - TAU * v(seed, p, 0));
        double rEff = p.reach * Ops.clamp(0.84 + 0.08 * lean + 0.08 * fbm(ks ^ 1L, 1.6 * ca, 1.6 * sa, 1.0, 2), 0.68, 1.0);
        double power = 1.8 + 0.35 * fbm(ks ^ 2L, 1.3 * ca, 1.3 * sa, 1.0, 2) - 0.15 * lean;
        double te = d / rEff;
        double y = te >= 1.0 ? p.foot : p.foot + (p.rise - p.foot) * Math.pow(1.0 - te, power);
        double h = p.rise - p.foot;
        if (v(seed, p, 1) < 0.6) {
            double off = Math.abs(Ops.remEuclid(a - TAU * v(seed, p, 2) + Math.PI, TAU) - Math.PI);
            double half = 0.32 + 0.12 * v(seed, p, 3);
            double across = 1.0 - smooth(half * 0.6, half, off);
            double down = smooth(0.17, 0.3, te) * (1.0 - smooth(0.55, 0.85, te));
            y -= h * (0.08 + 0.06 * v(seed, p, 4)) * across * down;
        }
        double n = Math.floor(9.0 + 6.0 * v(seed, p, 5));
        double wander = 2.2 * fbm(ks ^ 3L, px, pz, 70.0, 2);
        double g = 0.5 + 0.5 * Math.cos(a * n + wander);
        double flank = smooth(0.2, 0.36, te) * (1.0 - smooth(0.82, 0.98, te));
        double deep = 2.5 + 3.5 * (0.5 + 0.5 * fbm(ks ^ 4L, px, pz, 45.0, 2));
        double g2 = g * g;
        y -= deep * (g2 * g2) * flank;
        double ng = 1.0 - g;
        y += 1.6 * (ng * (ng * ng)) * flank;
        double lumps = smooth(0.24, 0.4, te);
        y += lumps * (2.4 * fbm(ks ^ 5L, px, pz, 22.0, 3) + 3.5 * fbm(ks ^ 6L, px, pz, 60.0, 2));
        double shore = 1.0 - smooth(3.0, 11.0, Math.abs(y - 63.0));
        y += shore * 6.5 * fbm(ks ^ 7L, px, pz, 18.0, 2);
        double near = cone(p.rise, p.reach, p.foot, d);
        double keep = 1.0 - smooth(p.crater * 1.25, p.crater * 2.4, d);
        y += (near - y) * keep;
        if (crater) {
            double q = d / p.crater, q2 = q * q;
            y = rimY - p.depth * (1.0 - q2 * q2);
        }
        float lava = p.hasLava() && crater && Math.ceil(y) < p.lava ? (float) p.lava : Float.NaN;
        yOut[0] = y;
        return new At((float) t, crater, lava);
    }

    /** A crater's column, block-exact (peaks.rs `CraterColumn`); {@code lavaTop} null where it holds no lava. */
    public record CraterColumn(int floor, Integer lavaTop, String top, String under, int clearTo) {
        /** How deep the crater's blocks go under its floor (and how far a gap under it is filled). */
        public static final int DEPTH = 4;
        public static final int SEAL = 10;
    }

    /** terrain.rs's crater cut: the crater's column at world column x z, or null off every crater. */
    public static CraterColumn craterColumn(World world, int x, int z) {
        if (!on()) return null;
        Column c = world.cachedColumn(x, z);
        if (c.peak != 2 || !c.volcano.crater()) return null;
        int floor = (int) Math.ceil(c.ground) - 1;
        double[] m = world.mapPoint(x, z);
        Peak p = null;
        for (Peak q : near(world, m[0], m[1]))
            if (q.kind == Kind.VOLCANO || q.kind == Kind.ISLAND) {
                p = q;
                break;
            }
        if (p == null) return null;
        int rimY = (int) Math.ceil(rimOf(p));
        boolean hasLevel = p.hasLava();
        int l = hasLevel ? (int) p.lava : 0;
        Integer lavaTop = hasLevel && floor < l - 1 ? l - 1 : null;
        long seed = world.seed();
        double fx = x, fz = z;
        double patch = Ops.perlin(seed ^ 0xC2A7L, fx / 5.0, fz / 5.0);
        double fine = Ops.perlin(seed ^ 0xC2A8L, fx / 2.3, fz / 2.3);
        String wall = patch > 0.1 ? "minecraft:basalt" : "minecraft:blackstone";
        String top, under;
        if (!hasLevel) {
            top = wall;
            under = wall;
        } else {
            int over = floor - (l - 1);
            if (lavaTop != null || over <= 1) {
                top = "minecraft:magma_block";
                under = "minecraft:magma_block";
            } else if (over <= 5) {
                top = over <= 3 && fine > 0.55 ? "minecraft:cinnabar"
                        : patch + 0.5 * fine > 0.25 ? "minecraft:sulfur" : "minecraft:netherrack";
                under = "minecraft:netherrack";
            } else if (over <= 7 && patch + fine > 0.6) {
                top = "minecraft:netherrack";
                under = wall;
            } else {
                top = wall;
                under = wall;
            }
        }
        return new CraterColumn(floor, lavaTop, top, under, rimY + CLEAR);
    }

    /**
     * A volcanic island's ground at map point px pz: out = {y, how far in from its waterline}; and where in it, or
     * null off every island's cone.
     */
    public static At island(World world, double px, double pz, double[] out) {
        if (!on() || withoutOn()) return null;
        long seed = world.seed();
        double cell = ISLAND[0];
        Peak p = site(world, 3, cellIndex(px, cell), cellIndex(pz, cell));
        if (p == null) return null;
        double d = Ops.hypot(px - p.x, pz - p.z);
        if (d >= p.reach) return null;
        double[] y = new double[1];
        At at = volcanoAt(seed, p, px, pz, d, y);
        out[0] = y[0];
        out[1] = Math.max((y[0] - 62.5) * 2.0, 0.0);
        return at;
    }

    private static List<Peak> within(World world, double px, double pz, double reach, int from) {
        List<Peak> out = new ArrayList<>();
        for (int g = from; g < 4; g++) {
            double cell = CELLS[g];
            long r = (long) Math.ceil(reach / cell) + 1;
            long ci = cellIndex(px, cell), cj = cellIndex(pz, cell);
            for (long j = cj - r; j <= cj + r; j++)
                for (long i = ci - r; i <= ci + r; i++) {
                    Peak p = site(world, GRIDS[g], i, j);
                    if (p != null && Ops.hypot(p.x - px, p.z - pz) <= reach) out.add(p);
                }
        }
        return out;
    }

    /** The volcanoes whose middles lie within {@code reach} of map point px pz. */
    public static List<Peak> volcanoesNear(World world, double px, double pz, double reach) {
        return within(world, px, pz, reach, 2);
    }

    /** The volcanoes (and volcanic islands) of the cells that hold map point px pz. */
    public static List<Peak> volcanoesInCell(World world, double px, double pz) {
        List<Peak> out = new ArrayList<>(2);
        for (int g = 2; g < 4; g++) {
            Peak p = site(world, GRIDS[g], cellIndex(px, CELLS[g]), cellIndex(pz, CELLS[g]));
            if (p != null) out.add(p);
        }
        return out;
    }

    /** Every peak whose middle lies within {@code reach} of map point px pz (for the preview's count). */
    public static List<Peak> allNear(World world, double px, double pz, double reach) {
        return within(world, px, pz, reach, 0);
    }
}
