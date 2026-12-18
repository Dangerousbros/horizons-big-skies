package horizons.ranges.map;

import static horizons.ranges.map.Ops.smooth;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/**
 * Port of continents/landform.rs: small and medium landforms (stage 5, docs/landforms.md), something to look at every
 * couple of hundred blocks and a landmark every 600-800, each where the land explains it.
 *
 * <p>Sites sit on two grids of the map: a common site in some of the COMMON-block cells and a landmark in some of the
 * LANDMARK-block cells. A site keeps its reach inside its own cell, so a column asks only its own two cells. Each
 * cell's site is chosen and sized from the land without landforms ({@code World.baseAtMap}), read once a thread and
 * kept. Then {@link #shape} builds it into the column, after the rock's strata and before the lip clamp, never within
 * reach of a stream.
 */
public final class Landform {
    private Landform() {}

    private static final double TAU = 2.0 * Math.PI;

    /** The common grid and the largest reach of a common site. */
    public static final double COMMON = 128.0;
    static final double COMMON_REACH = 28.0;
    /** The landmark grid and a landmark's reach. */
    public static final double LANDMARK = 576.0;
    static final double LANDMARK_REACH = 96.0;
    static final double COMMON_CHANCE = 0.45;
    static final double LANDMARK_CHANCE = 0.97;
    static final long LANDMARK_TRIES = 18;
    static final long LANDMARK_ANY = 10;
    static final double STREAM_CLEAR = 8.0;
    static final double MOUTH_CLEAR = 30.0;
    /** PLAIN_THIN.0, PLAIN_THIN.1: how often a pond, a bench lake is passed over on a plain. */
    static final double PLAIN_THIN0 = 0.85, PLAIN_THIN1 = 0.95;
    /** The crags' steps down cut this share as deep as their steps up. */
    static final double CRAG_CUT = 0.35;
    /** The fine roughness over all the land: how far it moves the ground (blocks) and its period (ROUGH). */
    static final double ROUGH0 = 1.25, ROUGH1 = 12.0;
    /** The bed code of a hot pool (magma, under the water; surface rule code 19). */
    public static final int MAGMA = 19;

    static double plainThin(World world, double x, double z, double most) {
        return most * smooth(0.0, 0.5, world.plainAt(x, z));
    }

    static double draw(long s, long salt) {
        return (double) (Ops.mix(s, salt) >>> 11) / (double) (1L << 53);
    }

    public enum Kind {
        // coast
        STACK, SKERRY, MARSH, SPIT, FAN,
        // water
        POND, TARN, SPRING, LAKE, HOT_POOL, OXBOW,
        // rock
        TOR, OUTCROP, ERRATIC, BOULDERS, HOODOOS, BUTTE, MESA, BASALT,
        // cold
        ICE_TONGUE, SCOURED;

        public String family() {
            return switch (this) {
                case STACK, SKERRY, MARSH, SPIT, FAN -> "coast";
                case POND, TARN, SPRING, LAKE, HOT_POOL, OXBOW -> "water";
                case TOR, OUTCROP, ERRATIC, BOULDERS, HOODOOS, BUTTE, MESA, BASALT -> "rock";
                case ICE_TONGUE, SCOURED -> "cold";
            };
        }

        public String label() {
            return switch (this) {
                case STACK -> "sea stacks";
                case SKERRY -> "skerry";
                case MARSH -> "salt marsh";
                case SPIT -> "spit";
                case FAN -> "river fan";
                case OXBOW -> "ox-bow";
                case POND -> "pond";
                case TARN -> "tarn";
                case SPRING -> "spring pool";
                case LAKE -> "bench lake";
                case HOT_POOL -> "hot pool";
                case TOR -> "tor";
                case OUTCROP -> "outcrop";
                case ERRATIC -> "erratic";
                case BOULDERS -> "boulder field";
                case HOODOOS -> "hoodoos";
                case BUTTE -> "butte";
                case MESA -> "mesa";
                case BASALT -> "basalt crag";
                case ICE_TONGUE -> "ice tongue";
                case SCOURED -> "scoured ridge";
            };
        }

        boolean still() {
            return this == POND || this == TARN || this == LAKE || this == HOT_POOL || this == SPRING;
        }
    }

    /**
     * One site: its kind, centre (map point), radius {@code r} and height or depth {@code h}, the ground its form
     * stands on ({@code base}) and a still water's level, a direction (dirX, dirZ: Rust's {@code dir}) and the reach
     * along it, and its own seed. Immutable; {@code with*} make changed copies (Rust's struct update).
     */
    public record Site(Kind kind, boolean landmark, double x, double z, double r, double h, double base, double level,
            double dirX, double dirZ, double reach, long seed) {
        Site withLevel(double v) {
            return new Site(kind, landmark, x, z, r, h, base, v, dirX, dirZ, reach, seed);
        }

        Site withLandmark() {
            return new Site(kind, true, x, z, r, h, base, level, dirX, dirZ, reach, seed);
        }

        Site withPlace(double nx, double nz, double nr) {
            return new Site(kind, landmark, nx, nz, nr, h, base, level, dirX, dirZ, reach, seed);
        }
    }

    /** What {@code column()} knows of a column when it shapes the landforms. */
    public record Here(double px, double pz, double hs, double ground, double toStream, double toMouth, double room,
            double temperature, double humidity) {}

    /** The landforms' result: the ground, still water (level NaN for none, and its bed), and a still water's held rim. */
    public static final class Shaped {
        public double ground;
        public double waterLevel = Double.NaN;
        public int waterBed;
        public double rim = Double.NEGATIVE_INFINITY;

        public boolean hasWater() {
            return !Double.isNaN(waterLevel);
        }
    }

    static double unit(long seed, long a, long b, long salt) {
        return (double) (Ops.mix4(seed, a, b, salt) >>> 11) / (double) (1L << 53);
    }

    static double arid(double t, double h) {
        return smooth(-0.15, -0.55, h) * (0.35 + 0.65 * smooth(0.0, 0.45, t));
    }

    /** The volcanic rock country (surface.rs's second cold suite: deepslate, basalt and tuff). */
    public static boolean volcanic(long seed, double wx, double wz, double t) {
        return t < -0.2 && Ops.fbm(seed ^ 0x57AAL, wx, wz, 2500.0, 2) > 0.1;
    }

    static double cliffed(long seed, double px, double pz) {
        return smooth(0.0, 0.35, Ops.fbm(seed ^ 0xC058L, px, pz, 2000.0, 2));
    }

    static double snowLine(double t) {
        return 178.0 + 115.0 * Ops.clamp(t, -0.8, 0.9);
    }

    /** Rust's {@code Rng::int(a, b)}: a + next % (b - a), unsigned. */
    static long rint(Ops.Rng r, long a, long b) {
        return a + Long.remainderUnsigned(r.nextU64(), b - a);
    }

    // ---- the sites, made once a thread ---------------------------------------------------------------------------

    private static final Object NO_SITE = new Object();

    /** A thread's cache of sites (Rust's thread-local SITES), direct-mapped by cell. */
    private static final class Cache {
        static final int SLOTS = 8192;
        final long[] seed = new long[SLOTS], cx = new long[SLOTS], cz = new long[SLOTS];
        final boolean[] landmark = new boolean[SLOTS];
        final Object[] val = new Object[SLOTS];
    }

    private static final ThreadLocal<Cache> SITES = ThreadLocal.withInitial(Cache::new);

    /** The site of a cell (a common cell, or a landmark's), made once a thread; null for none. */
    public static Site site(World world, boolean landmark, long cx, long cz) {
        long seed = world.seed();
        Cache c = SITES.get();
        int slot = (int) ((cx * 0x9E3779B97F4A7C15L ^ cz * 0xC2B2AE3D27D4EB4FL ^ seed ^ (landmark ? 0x5851F42DL : 0))
                >>> 51) & (Cache.SLOTS - 1);
        Object v = c.val[slot];
        if (v != null && c.seed[slot] == seed && c.cx[slot] == cx && c.cz[slot] == cz && c.landmark[slot] == landmark)
            return v == NO_SITE ? null : (Site) v;
        Site s = landmark ? findLandmark(world, cx, cz) : findCommon(world, cx, cz);
        c.seed[slot] = seed;
        c.cx[slot] = cx;
        c.cz[slot] = cz;
        c.landmark[slot] = landmark;
        c.val[slot] = s == null ? NO_SITE : s;
        return s;
    }

    /** The land about a point: the base column, and the mean, lowest and highest surface of a ring about it. */
    private record Look(Column c, double ringMean, double ringMin, double ringMax) {}

    private static Look look(World world, double x, double z, double r) {
        Column c = world.baseAtMap(x, z);
        double sum = 0.0, lo = Double.POSITIVE_INFINITY, hi = Double.NEGATIVE_INFINITY;
        for (int k = 0; k < 12; k++) {
            double a = (double) k * TAU / 12.0;
            double g = surfaceOf(world.baseAtMap(x + r * Math.cos(a), z + r * Math.sin(a)));
            sum += g;
            lo = Math.min(lo, g);
            hi = Math.max(hi, g);
        }
        return new Look(c, sum / 12.0, lo, hi);
    }

    private static double surfaceOf(Column c) {
        return c.water != Column.DRY ? c.water : Math.max((double) c.ground, 63.0);
    }

    /** Clear of streams and mouths by r + STREAM_CLEAR over a ring. */
    private static boolean clear(World world, double x, double z, double r) {
        Column c = world.baseAtMap(x, z);
        if (c.water != Column.DRY || (double) c.toWater < r + STREAM_CLEAR && (double) c.toWater < (double) c.toSea - 1.0)
            return false;
        for (int k = 0; k < 8; k++) {
            double a = (double) k * TAU / 8.0;
            Column e = world.baseAtMap(x + r * Math.cos(a), z + r * Math.sin(a));
            if (!(e.water == Column.DRY || (double) e.toSea <= 0.0 && e.ground < 63.0f)) return false;
        }
        return true;
    }

    private static Site findCommon(World world, long cx, long cz) {
        long seed = world.seed();
        if (unit(seed, cx, cz, 0x1A0) >= COMMON_CHANCE) return null;
        double span = COMMON - 2.0 * COMMON_REACH;
        for (long t = 0; t < 8; t++) {
            double x = (double) cx * COMMON + COMMON_REACH + span * unit(seed, cx, cz, 0x1A1 + t);
            double z = (double) cz * COMMON + COMMON_REACH + span * unit(seed, cx, cz, 0x1A5 + t);
            long s = Ops.mix4(seed, cx, cz, 0x1AA + t);
            Site site = commonAt(world, x, z, s);
            if (site != null) return site;
        }
        return null;
    }

    private static Site mk(Kind kind, double x, double z, long s, double rad, double hh, double base, double level,
            double dirX, double dirZ, double reach) {
        return new Site(kind, false, x, z, rad, hh, base, level, dirX, dirZ, reach, s);
    }

    private static final double[] SHORE_STEPS = {8.0, 14.0, 20.0, 28.0, 36.0};
    private static final double[] SPIT_FAR = {16.0, 24.0, 32.0, 44.0, 56.0, 70.0};

    private static double own(long seed, double x, double z, long k) {
        long m = Ops.mix(seed, Double.doubleToRawLongBits(x), Double.doubleToRawLongBits(z), 0x5917L, k);
        return (double) Long.remainderUnsigned(m, 10_000L) / 10_000.0;
    }

    private static Site commonAt(World world, double x, double z, long s) {
        long seed = world.seed();
        Ops.Rng r = new Ops.Rng(s);
        Column c = world.baseAtMap(x, z);
        if (c.isle) return null;
        double g = c.ground;
        double t = c.temperature, h = c.humidity;
        // the sea: a fan of sand off a small river's mouth
        if (g < 63.0 && g > 57.0 && c.water == Column.DRY && cliffed(seed, x, z) < 0.4) {
            double[] mouth = new double[5];
            if (mouthNear(world, x, z, 10.0, mouth) && mouth[4] <= 8.0 && r.f64() < 0.7) {
                double rad = r.uniform(10.0, 16.0), hh = r.uniform(0.6, 1.4);
                // (the mouth kept in `base` and `level` as z and x)
                return mk(Kind.FAN, x, z, s, rad, hh, mouth[1], mouth[0], mouth[2], mouth[3], mouth[4]);
            }
        }
        if (g < 61.0 && c.water == Column.DRY) {
            if (c.toWater > 0.0f && g > 63.0 - 14.0) {
                // the shore: the nearest land within 40 blocks, and how high it stands
                boolean found = false;
                double bd = 0, bdx = 0, bdz = 0, btop = 0;
                for (int k = 0; k < 16; k++) {
                    double a = (double) k * TAU / 16.0;
                    double dx = Math.cos(a), dz = Math.sin(a);
                    for (double d : SHORE_STEPS) {
                        Column e = world.baseAtMap(x + dx * d, z + dz * d);
                        if (e.ground >= 63.0f) {
                            if (e.water != Column.DRY) break;
                            if (!found || d < bd) {
                                float top = e.ground;
                                for (int j = 1; j <= 4; j++)
                                    top = Math.max(top, world.baseAtMap(x + dx * (d + 6.0 * j), z + dz * (d + 6.0 * j)).ground);
                                found = true;
                                bd = d;
                                bdx = dx;
                                bdz = dz;
                                btop = top;
                            }
                            break;
                        }
                    }
                }
                if (!found) return null;
                double d = bd, top = btop;
                double[] dir = {bdx, bdz};
                if (d < 10.0 || worldMouthNear(world, x, z)) return null;
                double cliff = cliffed(seed, x, z);
                // across an inlet's mouth on a low coast: a spit of sand
                if (cliff < 0.4 && r.f64() < 0.6) {
                    double[] back = {-dir[0], -dir[1]};
                    double far = Double.NaN;
                    for (double e : SPIT_FAR) {
                        Column bc = world.baseAtMap(x + back[0] * e, z + back[1] * e);
                        if (bc.ground >= 63.0f && bc.water == Column.DRY) {
                            far = e;
                            break;
                        }
                    }
                    boolean free = Double.isNaN(far) && own(seed, x, z, 0) < 0.7;
                    double hooked = (0.3 + 0.25 * own(seed, x, z, 1)) * (own(seed, x, z, 2) < 0.5 ? -1.0 : 1.0);
                    if (Double.isNaN(far) && free) far = 30.0 + 20.0 * own(seed, x, z, 3);
                    if (!Double.isNaN(far)) {
                        double gap = d + far;
                        double len = Math.min(gap * r.uniform(0.55, 0.75), d + COMMON_REACH - 5.0);
                        boolean clear = true;
                        int steps = (int) (len / 8.0);
                        for (int j = 0; j <= steps && clear; j++) {
                            double tt = d - j * 8.0;
                            double sx = x + dir[0] * tt, sz = z + dir[1] * tt;
                            for (int k = 0; k < 8; k++) {
                                double a = (double) k * TAU / 8.0;
                                if (world.baseAtMap(sx + 24.0 * Math.cos(a), sz + 24.0 * Math.sin(a)).water != Column.DRY) {
                                    clear = false;
                                    break;
                                }
                            }
                        }
                        if (clear && gap > 30.0 && d < COMMON_REACH - 4.0) {
                            double hook = free ? hooked : r.uniform(-0.25, 0.25);
                            double rad = r.uniform(2.5, 4.0);
                            return mk(Kind.SPIT, x, z, s, rad, hook, g, len, dir[0], dir[1], d);
                        }
                    }
                }
                if (cliff > 0.35 && top > 68.0) {
                    double height = (top - 63.0) * r.uniform(0.55, 1.0);
                    double rad = r.uniform(3.0, 6.5);
                    return mk(Kind.STACK, x, z, s, rad, Ops.clamp(height, 6.0, 30.0), g, 0.0, dir[0], dir[1], d);
                }
                if (cliff < 0.4) {
                    double rad = r.uniform(3.5, 7.0), hh = r.uniform(1.0, 3.0);
                    return mk(Kind.SKERRY, x, z, s, rad, hh, g, 0.0, dir[0], dir[1], d);
                }
            }
            return null;
        }
        if (c.water != Column.DRY || g < 63.5) return null;
        double toSea = c.toSea;
        double dry = arid(t, h);
        double slope = c.slope;
        boolean aboveSnow = g > snowLine(t) - 10.0;
        // salt marsh: low, flat ground by the sea at the head of an inlet
        if (g < 66.5 && toSea < 30.0 && slope < 0.05 && dry < 0.4 && t > -0.5)
            return mk(Kind.MARSH, x, z, s, r.uniform(12.0, 24.0), 0.0, g, 0.0, 1.0, 0.0, 0.0);
        // a spring at a stream's head within reach
        double[] spring = new double[3];
        if (springNear(world, x, z, COMMON_REACH - 6.0, spring) && dry < 0.5) {
            boolean inland = true;
            for (int k = 0; k < 12 && inland; k++) {
                double a = (double) k * TAU / 12.0;
                inland = world.baseAtMap(spring[0] + 10.0 * Math.cos(a), spring[1] + 10.0 * Math.sin(a)).ground >= 64.0f;
            }
            if (inland) {
                double rad = r.uniform(2.5, 4.5);
                return mk(Kind.SPRING, spring[0], spring[1], s, rad, 1.5, spring[2], spring[2], 1.0, 0.0, 0.0);
            }
        }
        Look l = look(world, x, z, 16.0);
        double hollow = l.ringMean - g;
        // a still water: a pond on a flat floor, a tarn in a high hollow, a hot pool in the volcanic country
        if ((aboveSnow || (double) c.tier > 100.0) && hollow > 1.0 && dry < 0.5) {
            double rad = r.uniform(6.0, 11.0);
            if (pondOk(world, x, z, slope, toSea, rad)) {
                double hh = r.uniform(2.0, 4.0);
                return still(world, mk(Kind.TARN, x, z, s, rad, hh, g, 0.0, 1.0, 0.0, 0.0));
            }
        }
        if (aboveSnow && slope > 0.15 && hollow > 1.0) {
            // an ice tongue down the hollow
            float gx = world.baseAtMap(x + 4.0, z).ground - world.baseAtMap(x - 4.0, z).ground;
            float gz = world.baseAtMap(x, z + 4.0).ground - world.baseAtMap(x, z - 4.0).ground;
            double len = Math.max((double) hypotf(gx, gz), 1e-6);
            double rad = r.uniform(4.0, 7.0), reach = r.uniform(14.0, 24.0);
            return mk(Kind.ICE_TONGUE, x, z, s, rad, 0.0, g, 0.0, -(double) gx / len, -(double) gz / len, reach);
        }
        // an ox-bow: a crescent of still water cut off on the flat floor beside a wide river
        if (slope < 0.12 && dry < 0.5 && g < 140.0) {
            double[] rn = new double[2];
            if (riverNear(world, x, z, 48.0, rn) && rn[1] >= 2.5 && rn[0] > 20.0) {
                double distR = rn[0];
                double width = r.uniform(2.5, 4.0);
                double rad = r.uniform(8.0, Math.max(Math.min(distR - width - STREAM_CLEAR - 1.0, 16.0), 8.5));
                if (clear(world, x, z, rad + width) && toSea > rad + 30.0) {
                    double a = r.uniform(0.0, TAU);
                    Site site = mk(Kind.OXBOW, x, z, s, rad + width, 1.5, g, 0.0, Math.cos(a), Math.sin(a), width);
                    Site st = still(world, site);
                    if (st != null) return st;
                }
            }
        }
        if (slope < 0.1 && dry < 0.45 && g < 150.0 && hollow > -4.0 && draw(s, 0x9A1D) >= plainThin(world, x, z, PLAIN_THIN0)) {
            double rad = r.uniform(5.0, 10.0);
            if (pondOk(world, x, z, slope, toSea, rad)) {
                boolean hot = volcanic(seed, x, z, t) && r.f64() < 0.25;
                Kind kind = hot ? Kind.HOT_POOL : Kind.POND;
                double hh = r.uniform(1.5, 3.0);
                return still(world, mk(kind, x, z, s, rad, hh, g, 0.0, 1.0, 0.0, 0.0));
            }
        }
        double ridge = g - l.ringMean;
        // the dry country: a cluster of hoodoos
        if (dry > 0.55 && r.f64() < 0.6 && clear(world, x, z, 12.0)) {
            double rad = r.uniform(7.0, 12.0), hh = r.uniform(10.0, 18.0);
            return mk(Kind.HOODOOS, x, z, s, rad, hh, Math.min(l.ringMin, g), 0.0, 1.0, 0.0, 0.0);
        }
        // a ridge: a tor (a basalt crag in the volcanic country), or wind-scoured rock above the snow line
        if (ridge > 2.0 && clear(world, x, z, 8.0)) {
            if (aboveSnow) return mk(Kind.SCOURED, x, z, s, r.uniform(10.0, 18.0), 0.0, g, 0.0, 1.0, 0.0, 0.0);
            Kind kind = volcanic(seed, x, z, t) ? Kind.BASALT : Kind.TOR;
            double rad = r.uniform(4.0, 8.0), hh = r.uniform(4.0, 9.0);
            return mk(kind, x, z, s, rad, hh, g, 0.0, 1.0, 0.0, 0.0);
        }
        if (!clear(world, x, z, 6.0)) return null;
        // open ground, now and then: a low outcrop, a lone erratic, or a field of boulders
        double u = r.f64();
        if (u < 0.13 && slope < 0.6) {
            Kind kind = volcanic(seed, x, z, t) ? Kind.BASALT : Kind.OUTCROP;
            double rad = r.uniform(4.0, 7.0), hh = r.uniform(1.5, 3.5);
            return mk(kind, x, z, s, rad, hh, g, 0.0, 1.0, 0.0, 0.0);
        }
        if (u < 0.25 && slope < 0.5) {
            double rad = r.uniform(2.0, 3.5), hh = r.uniform(2.5, 4.5);
            return mk(Kind.ERRATIC, x, z, s, rad, hh, g, 0.0, 1.0, 0.0, 0.0);
        }
        if (u < 0.37) return mk(Kind.BOULDERS, x, z, s, r.uniform(10.0, 18.0), 0.0, g, 0.0, 1.0, 0.0, 0.0);
        return null;
    }

    /** Rust's f32::hypot (libm hypotf): the double hypot of two floats, rounded to float. */
    static float hypotf(float a, float b) {
        return (float) Math.sqrt((double) a * a + (double) b * b);
    }

    private static boolean pondOk(World world, double x, double z, double slope, double toSea, double rad) {
        return slope < 0.12 && clear(world, x, z, 1.7 * rad + 4.0) && toSea > rad + 24.0;
    }

    private static final double[] STILL_RINGS = {0.0, 1.5, 3.0, 4.5};

    /** A still water's level: a block under the lowest ground of rings about it; null where that leaves no water. */
    private static Site still(World world, Site site) {
        double rim = Double.POSITIVE_INFINITY;
        double wobble = stillWobble(site.kind);
        for (double ring : STILL_RINGS)
            for (int k = 0; k < 40; k++) {
                double a = (double) k * TAU / 40.0;
                double r = site.r * wob(site, a, wobble) + ring;
                Column e = world.baseAtMap(site.x + r * Math.cos(a), site.z + r * Math.sin(a));
                if (e.water != Column.DRY || e.ground < 64.0f) return null;
                rim = Math.min(rim, e.ground);
            }
        double level = Math.min(Math.floor(rim - 1.0), Math.floor(site.base - 1.0));
        if (level <= 64.0) return null;
        return site.withLevel(level);
    }

    private static boolean worldMouthNear(World world, double x, double z) {
        for (int k = 0; k < 8; k++) {
            double a = (double) k * TAU / 8.0;
            if (world.baseAtMap(x + MOUTH_CLEAR * Math.cos(a), z + MOUTH_CLEAR * Math.sin(a)).water != Column.DRY) return true;
        }
        return world.baseAtMap(x, z).water != Column.DRY;
    }

    private static Site findLandmark(World world, long cx, long cz) {
        long seed = world.seed();
        if (unit(seed, cx, cz, 0x2A0) >= LANDMARK_CHANCE) return null;
        double span = LANDMARK - 2.0 * LANDMARK_REACH;
        for (long t = 0; t < LANDMARK_TRIES; t++) {
            double x = (double) cx * LANDMARK + LANDMARK_REACH + span * unit(seed, cx, cz, 0x2A1 + t);
            double z = (double) cz * LANDMARK + LANDMARK_REACH + span * unit(seed, cx, cz, 0x2B1 + t);
            long s = Ops.mix4(seed, cx, cz, 0x2C1 + t);
            Site site = landmarkAt(world, x, z, s, t >= LANDMARK_ANY);
            if (site != null) return site.withLandmark();
        }
        return null;
    }

    private static Site lm(Kind kind, double x, double z, long s, double rad, double hh, double base) {
        return new Site(kind, true, x, z, rad, hh, base, 0.0, 1.0, 0.0, 0.0, s);
    }

    private static Site landmarkAt(World world, double x, double z, long s, boolean late) {
        long seed = world.seed();
        Ops.Rng r = new Ops.Rng(s);
        Column c = world.baseAtMap(x, z);
        if (c.isle) return null;
        double g = c.ground;
        double t = c.temperature, h = c.humidity;
        // off a cliffed headland: a great stack and its fellows
        if (g < 61.0) {
            Site site = commonAt(world, x, z, s);
            if (site == null || site.kind != Kind.STACK) return null;
            return new Site(site.kind, site.landmark, site.x, site.z, site.r * 1.5, Math.min(site.h * 1.3, 42.0), site.base,
                    site.level, site.dirX, site.dirZ, site.reach, site.seed);
        }
        if (c.water != Column.DRY || g < 66.0) return null;
        double dry = arid(t, h);
        double slope = c.slope;
        // a butte or mesa in the dry country
        if (dry > 0.5 && slope < 0.25) {
            if (r.f64() < 0.5 && clear(world, x, z, 16.0) && (double) c.toSea > 90.0) {
                double rad = r.uniform(42.0, 72.0);
                Look l = look(world, x, z, rad);
                return lm(Kind.MESA, x, z, s, rad, r.uniform(18.0, 34.0), Math.min(l.ringMin, g));
            }
            double rad = r.uniform(16.0, 34.0);
            if (clear(world, x, z, rad + 6.0)) {
                Look l = look(world, x, z, rad + 4.0);
                return lm(Kind.BUTTE, x, z, s, rad, r.uniform(16.0, 32.0), Math.min(l.ringMin, g));
            }
            return null;
        }
        // a lake on a bench: flat ground walled on one side by the strata
        if (slope < 0.08 && dry < 0.5 && g < 200.0 && draw(s, 0x9A1E) >= plainThin(world, x, z, PLAIN_THIN1)) {
            double rad = r.uniform(16.0, 28.0);
            Look l = look(world, x, z, rad + 10.0);
            if (l.ringMax - g > 8.0 && clear(world, x, z, 1.7 * rad + 4.0) && (double) c.toSea > rad + 40.0) {
                Site lake = still(world, lm(Kind.LAKE, x, z, s, rad, r.uniform(3.0, 6.0), g));
                if (lake != null) return lake;
            }
        }
        // a great tor or basalt crag on a high ridge
        Look l = look(world, x, z, 24.0);
        if (g - l.ringMean > 5.0 && (double) c.tier > 70.0 && clear(world, x, z, 12.0)) {
            Kind kind = volcanic(seed, x, z, t) ? Kind.BASALT : Kind.TOR;
            double rad = r.uniform(8.0, 14.0);
            return lm(kind, x, z, s, rad, r.uniform(9.0, 16.0), g);
        }
        // (stage 6) in the snows: a great ice tongue down a high hollow
        if (g > snowLine(t) - 10.0 && slope > 0.12 && l.ringMean - g > 1.0) {
            float gx = world.baseAtMap(x + 4.0, z).ground - world.baseAtMap(x - 4.0, z).ground;
            float gz = world.baseAtMap(x, z + 4.0).ground - world.baseAtMap(x, z - 4.0).ground;
            double len = Math.max((double) hypotf(gx, gz), 1e-6);
            // (the struct update's fields first: the reach is drawn before the radius)
            double reach = r.uniform(45.0, 80.0);
            double rad = r.uniform(8.0, 13.0);
            return new Site(Kind.ICE_TONGUE, true, x, z, rad, 0.0, g, 0.0, -(double) gx / len, -(double) gz / len, reach, s);
        }
        if (!late) return null;
        // and where nothing else stands in a landmark's cell: a great tor on a knoll
        if (g - l.ringMean > 2.5 && clear(world, x, z, 12.0)) {
            Kind kind = volcanic(seed, x, z, t) ? Kind.BASALT : Kind.TOR;
            double rad = r.uniform(7.0, 11.0);
            return lm(kind, x, z, s, rad, r.uniform(8.0, 13.0), g);
        }
        return null;
    }

    // ---- streams near a map point (landform.rs `impl World`) -------------------------------------------------------

    /**
     * The nearest stream water within {@code reach} of map point x z (landform.rs `World::river_near`): out = {its
     * distance from the water's edge, its half width}; false for none.
     */
    public static boolean riverNear(World world, double x, double z, double reach, double[] out) {
        double[] loc = new double[2];
        Tile tile = world.located(x, z, loc);
        if (tile == null) return false;
        double lx = loc[0], lz = loc[1];
        int cell = Tile.cellAt(lx, lz);
        double[] co = new double[2];
        boolean found = false;
        double be = 0, bh = 0;
        for (int e = tile.start[cell], end = tile.start[cell + 1]; e < end; e++) {
            int k = tile.index[e];
            if (!tile.linkHolds(k, lx, lz)) continue;
            for (int p = tile.linkFirst(k), pe = tile.linkLast(k); p < pe; p++) {
                int o = p * Tile.PS;
                Tile.cone(tile.pieces, o, lx, lz, co);
                double edge = co[0] - tile.pieces[o + Tile.HALF];
                if (edge <= reach && (!found || edge < be)) {
                    found = true;
                    be = edge;
                    bh = tile.pieces[o + Tile.HALF];
                }
            }
        }
        if (found) {
            out[0] = be;
            out[1] = bh;
        }
        return found;
    }

    /**
     * A stream's mouth (the end of a channel into the sea) within {@code reach} of map point x z (landform.rs
     * `World::mouth_near`): out = {x, z, dirX, dirZ (out to sea), its half width}; false for none.
     */
    public static boolean mouthNear(World world, double x, double z, double reach, double[] out) {
        double[] loc = new double[2];
        Tile tile = world.located(x, z, loc);
        if (tile == null) return false;
        double lx = loc[0], lz = loc[1];
        double ox = x - lx, oz = z - lz;
        int cell = Tile.cellAt(lx, lz);
        float[] pc = tile.pieces;
        boolean found = false;
        double bd = 0;
        for (int e = tile.start[cell], end = tile.start[cell + 1]; e < end; e++) {
            int k = tile.index[e];
            if (!tile.linkHolds(k, lx, lz)) continue;
            int first = tile.linkFirst(k), last = tile.linkLast(k);
            if (last <= first) continue;
            int o = (last - 1) * Tile.PS;
            if (tile.linkDown(k) != -1 || pc[o + Tile.LEVEL] > 63.5f) continue;
            double bx = pc[o + Tile.BX], bz = pc[o + Tile.BZ];
            double dx = bx - pc[o + Tile.AX], dz = bz - pc[o + Tile.AZ];
            double len = Math.max(Ops.hypot(dx, dz), 1e-6);
            double d = Ops.hypot(bx - lx, bz - lz);
            if (d <= reach && (!found || d < bd)) {
                found = true;
                bd = d;
                out[0] = bx + ox;
                out[1] = bz + oz;
                out[2] = dx / len;
                out[3] = dz / len;
                out[4] = pc[o + Tile.HALF];
            }
        }
        return found;
    }

    /**
     * The head of a stream (its first piece's start) within {@code reach} of map point x z (landform.rs
     * `World::spring_near`): out = {x, z, its level}; false for none.
     */
    public static boolean springNear(World world, double x, double z, double reach, double[] out) {
        double[] loc = new double[2];
        Tile tile = world.located(x, z, loc);
        if (tile == null) return false;
        double lx = loc[0], lz = loc[1];
        double ox = x - lx, oz = z - lz;
        int cell = Tile.cellAt(lx, lz);
        int[] near = new int[tile.start[cell + 1] - tile.start[cell]];
        int nn = 0;
        for (int e = tile.start[cell], end = tile.start[cell + 1]; e < end; e++) {
            int k = tile.index[e];
            if (tile.linkHolds(k, lx, lz)) near[nn++] = k;
        }
        float[] pc = tile.pieces;
        boolean found = false;
        double bd = 0;
        for (int a = 0; a < nn; a++) {
            int k = near[a];
            int first = tile.linkFirst(k);
            if (tile.linkInts[k * Tile.LI + 4] != 1 || tile.linkLast(k) <= first) continue;
            boolean head = true;
            for (int b = 0; b < nn && head; b++) head = tile.linkDown(near[b]) != k;
            if (!head) continue;
            int o = first * Tile.PS;
            double hx = pc[o + Tile.AX], hz = pc[o + Tile.AZ];
            double d = Ops.hypot(hx - lx, hz - lz);
            if (d <= reach && pc[o + Tile.LEVEL] > 66.0f && (!found || d < bd)) {
                found = true;
                bd = d;
                out[0] = hx + ox;
                out[1] = hz + oz;
                out[2] = pc[o + Tile.LEVEL];
            }
        }
        return found;
    }

    // ---- building the landforms into a column --------------------------------------------------------------------

    /** The sites whose cells hold the map point: out[0] the common one, out[1] the landmark (null for none). */
    private static void sitesAt(World world, double px, double pz, Site[] out) {
        out[0] = site(world, false, (long) Math.floor(px / COMMON), (long) Math.floor(pz / COMMON));
        out[1] = site(world, true, (long) Math.floor(px / LANDMARK), (long) Math.floor(pz / LANDMARK));
    }

    static double dist(Site site, double px, double pz, double wobble) {
        double dx = px - site.x, dz = pz - site.z;
        double d = Ops.hypot(dx, dz);
        return d / (site.r * wob(site, Math.atan2(dz, dx), wobble));
    }

    static double wob(Site site, double a, double wobble) {
        double ca = Math.cos(a), sa = Math.sin(a);
        return 1.0 + wobble * Ops.perlin(site.seed, ca * 1.3 + 3.1, sa * 1.3 + 7.7)
                + 0.4 * wobble * Ops.perlin(site.seed ^ 1L, ca * 3.1 + 5.3, sa * 3.1 + 1.9);
    }

    static double stillWobble(Kind kind) {
        return kind == Kind.SPRING ? 0.25 : 0.5;
    }

    private static final boolean ALL_OFF;
    private static final Set<String> OFF = new HashSet<>();

    static {
        String v = System.getenv("RANGES_LANDFORMS");
        if (v == null) v = "";
        ALL_OFF = v.trim().equals("off");
        for (String f : v.split(",", -1)) {
            String t = f.trim();
            if (t.startsWith("-")) OFF.add(t.substring(1));
        }
    }

    /** Whether a family's landforms are on ({@code RANGES_LANDFORMS=off}, or {@code -coast,-rock}). */
    public static boolean on(String family) {
        return !ALL_OFF && !OFF.contains(family);
    }

    private static final ThreadLocal<Site[]> SCRATCH = ThreadLocal.withInitial(() -> new Site[2]);

    /** The landforms built into a column. */
    public static Shaped shape(World world, Here here) {
        Shaped out = new Shaped();
        out.ground = here.ground;
        if (!on("all")) return out;
        double dry = arid(here.temperature, here.humidity);
        if (dry > 0.6 && here.room > 1.5 && on("rock")) {
            long seed = world.seed();
            double a = 0.6 + 1.2 * Ops.fbm(seed ^ 0xD0E1L, here.px, here.pz, 900.0, 1);
            double spacing = 18.0 + 9.0 * Ops.fbm(seed ^ 0xD0E4L, here.px, here.pz, 450.0, 1);
            double d = (here.px * Math.cos(a) + here.pz * Math.sin(a)) / spacing
                    + 2.4 * Ops.fbm(seed ^ 0xD0E2L, here.px, here.pz, 70.0, 2)
                    + 0.8 * Ops.fbm(seed ^ 0xD0E5L, here.px, here.pz, 25.0, 1);
            double rr = 1.0 - Math.abs(Math.sin(Math.PI * d));
            double ridge = rr * rr;
            double field = smooth(-0.15, 0.25, Ops.fbm(seed ^ 0xD0E6L, here.px, here.pz, 300.0, 2));
            double amp = 3.0 * smooth(0.6, 0.8, dry) * field * (0.6 + 0.4 * Ops.fbm(seed ^ 0xD0E3L, here.px, here.pz, 200.0, 1));
            out.ground += Math.min(amp * ridge, 0.4 * here.room);
        }
        Site[] at = SCRATCH.get();
        sitesAt(world, here.px, here.pz, at);
        Site s0 = at[0] != null && on(at[0].kind.family()) ? at[0] : null;
        Site s1 = at[1] != null && on(at[1].kind.family()) ? at[1] : null;
        if (s0 != null) build(s0, here, out);
        if (s1 != null) build(s1, here, out);
        if (s0 != null && s0.kind.still()) settle(s0, here, out);
        if (s1 != null && s1.kind.still()) settle(s1, here, out);
        return out;
    }

    /** Where two still waters' sites overlap: each one's rim still holds its level, and the higher water stands. */
    private static void settle(Site site, Here here, Shaped out) {
        double d = dist(site, here.px, here.pz, stillWobble(site.kind));
        if (d < 1.0) {
            if (!out.hasWater() || out.waterLevel <= site.level) {
                Shaped alone = new Shaped();
                alone.ground = out.ground;
                build(site, here, alone);
                out.ground = alone.ground;
                if (alone.hasWater()) {
                    out.waterLevel = alone.waterLevel;
                    out.waterBed = alone.waterBed;
                }
            }
        } else if (d < 1.0 + 4.0 / site.r && (!out.hasWater() || out.waterLevel < site.level)) {
            out.ground = Math.max(out.ground, site.level + 0.5);
            out.rim = Math.max(out.rim, site.level + 0.5);
        }
    }

    private static void build(Site site, Here here, Shaped out) {
        double px = here.px, pz = here.pz;
        long seed = site.seed;
        switch (site.kind) {
            case STACK -> {
                double top = Double.NEGATIVE_INFINITY;
                Ops.Rng r = new Ops.Rng(seed);
                int n = 1 + (int) rint(r, 0, 3);
                for (int i = 0; i < n; i++) {
                    double ox = 0.0, oz = 0.0;
                    if (i != 0) {
                        ox = r.uniform(-10.0, 10.0);
                        oz = r.uniform(-10.0, 10.0);
                    }
                    double rad = i == 0 ? site.r : site.r * r.uniform(0.35, 0.7);
                    double hh = i == 0 ? site.h : site.h * r.uniform(0.3, 0.8);
                    Site sub = site.withPlace(site.x + ox, site.z + oz, rad);
                    double d = dist(sub, px, pz, 0.3);
                    if (d < 1.0) {
                        double crown = 63.0 + hh * (1.0 - 0.25 * d * d) + 1.5 * Ops.perlin(seed ^ (long) i, px / 4.0, pz / 4.0);
                        top = Math.max(top, crown);
                    }
                }
                if (top > out.ground) out.ground = top;
            }
            case SKERRY -> {
                double d = dist(site, px, pz, 0.45);
                if (d < 1.0) {
                    double crown = 62.5 + site.h * (1.0 - d * d) + Ops.perlin(seed, px / 3.0, pz / 3.0);
                    out.ground = Math.max(out.ground, crown);
                }
                if (site.reach < 20.0) {
                    double dx = px - site.x, dz = pz - site.z;
                    double along = dx * site.dirX + dz * site.dirZ;
                    double across = Math.abs(-dx * site.dirZ + dz * site.dirX);
                    double w = 2.5 + 1.0 * Ops.perlin(seed ^ 3L, along / 9.0, 0.5);
                    if (along >= 0.0 && along <= site.reach + 4.0 && across < w)
                        out.ground = Math.max(out.ground, 63.0 + 0.6 * (1.0 - across / w));
                }
            }
            case MARSH, BOULDERS, ICE_TONGUE, SCOURED -> {}
            case OXBOW -> {
                double dx = px - site.x, dz = pz - site.z;
                double d = Ops.hypot(dx, dz);
                double mid = site.r - site.reach;
                double wobble = 1.0 + 0.15 * Ops.perlin(seed, Math.atan2(dz, dx) * 1.5, 0.7);
                double off = Math.abs(d - mid * wobble) / site.reach;
                double facing = d > 0.0 ? (dx * site.dirX + dz * site.dirZ) / d : 1.0;
                double horn = 1.0 - smooth(-0.1, 0.35, facing);
                if (off < horn) {
                    double q = off / Math.max(horn, 1e-6);
                    double bottom = Math.max(site.level - 0.6 - site.h * (1.0 - q * q), 63.5);
                    out.ground = Math.min(out.ground, bottom);
                    out.waterBed = Ops.fbm(seed, px, pz, 9.0, 1) > 0.0 ? World.MUD : World.CLAY;
                    out.waterLevel = site.level;
                } else if (off < horn + 1.5 && horn > 0.0) {
                    out.ground = Math.max(out.ground, site.level + 0.5);
                }
            }
            case FAN -> {
                double dx = px - site.level, dz = pz - site.base;
                double along = dx * site.dirX + dz * site.dirZ;
                double d = Ops.hypot(dx, dz);
                double across = Math.abs(-dx * site.dirZ + dz * site.dirX);
                if (along > 0.0 && d < site.r && across > site.reach + 2.0) {
                    double lobe = Ops.fbm(seed, px, pz, 7.0, 2) + 0.5 * (1.0 - d / site.r);
                    double top = 62.3 + site.h * lobe;
                    out.ground = Math.max(out.ground, Math.min(top, 63.4));
                }
            }
            case SPIT -> {
                double sx = site.x + site.dirX * site.reach, sz = site.z + site.dirZ * site.reach;
                double dx = px - sx, dz = pz - sz;
                double along = -(dx * site.dirX + dz * site.dirZ);
                if (along >= -4.0 && along <= site.level) {
                    double t = Math.max(along / site.level, 0.0);
                    double bend = site.h * site.level * t * t;
                    double across = (-dx * site.dirZ + dz * site.dirX) - bend;
                    double w = site.r * (1.0 - 0.5 * t) * (1.0 + 0.3 * Ops.perlin(seed ^ 5L, along / 11.0, 0.3));
                    if (Math.abs(across) < w) {
                        double q = across / w;
                        double k = 1.0 - q * q;
                        out.ground = Math.max(out.ground, 62.6 + 1.0 * k * (1.0 - 0.6 * t));
                    }
                }
            }
            case POND, TARN, LAKE, HOT_POOL, SPRING -> {
                double d = dist(site, px, pz, stillWobble(site.kind));
                if (d < 1.0) {
                    double bottom = Math.max(site.level - 0.6 - site.h * Math.max(1.0 - d * d, 0.0), 63.5);
                    if (bottom < out.ground) out.ground = bottom;
                    out.waterBed = switch (site.kind) {
                        case HOT_POOL -> MAGMA;
                        case TARN, LAKE, SPRING -> World.GRAVEL;
                        default -> Ops.fbm(seed, px, pz, 9.0, 1) > 0.0 ? World.MUD : World.CLAY;
                    };
                    out.waterLevel = site.level;
                } else if (d < 1.0 + 4.0 / site.r) {
                    out.ground = Math.max(out.ground, site.level + 0.5);
                }
            }
            case TOR, BASALT, OUTCROP -> {
                Ops.Rng r = new Ops.Rng(seed);
                int n = 2 + (int) rint(r, 0, 3);
                double cell = site.kind == Kind.BASALT ? 4.0 : 3.0;
                for (int i = 0; i < n; i++) {
                    double ox = 0.0, oz = 0.0;
                    if (i != 0) {
                        ox = r.uniform(-0.6, 0.6) * site.r;
                        oz = r.uniform(-0.6, 0.6) * site.r;
                    }
                    double rad = site.r * (i == 0 ? 0.6 : r.uniform(0.25, 0.5));
                    double hh = site.h * (i == 0 ? 1.0 : r.uniform(0.4, 0.85));
                    double dx = Math.abs(px - site.x - ox), dz = Math.abs(pz - site.z - oz);
                    double dx2 = dx * dx, dz2 = dz * dz;
                    double sq = Math.pow(dx2 * dx2 + dz2 * dz2, 0.25) / rad;
                    if (sq < 1.0) {
                        double jag;
                        if (site.kind == Kind.BASALT) {
                            double u = Math.floor(px / cell), v = Math.floor(pz / cell);
                            jag = 3.0 * unit(seed, (long) u, (long) v, 0xBA5);
                        } else {
                            jag = Ops.round(2.0 * Ops.perlin(seed ^ (long) i, px / 3.5, pz / 3.5));
                        }
                        double top = site.base + Math.floor(hh * (1.0 - 0.3 * sq * sq) + jag);
                        out.ground = Math.max(out.ground, top);
                    }
                }
            }
            case ERRATIC -> {
                double d = dist(site, px, pz, 0.35);
                if (d < 1.0) out.ground = Math.max(out.ground, site.base + site.h * Math.sqrt(1.0 - d * d));
            }
            case HOODOOS -> {
                Ops.Rng r = new Ops.Rng(seed);
                int n = 3 + (int) rint(r, 0, 5);
                for (int i = 0; i < n; i++) {
                    double a = r.uniform(0.0, TAU);
                    double off = i == 0 ? 0.0 : r.uniform(0.3, 1.0) * site.r;
                    double cx = site.x + off * Math.cos(a), cz = site.z + off * Math.sin(a);
                    double rad = r.uniform(2.0, 3.2);
                    double hh = site.h * r.uniform(0.5, 1.0);
                    double d = Ops.hypot(px - cx, pz - cz);
                    if (d < rad) out.ground = Math.max(out.ground, site.base + hh);
                    else if (d < rad + 2.0) out.ground = Math.max(out.ground, site.base + 0.3 * hh * (1.0 - (d - rad) / 2.0));
                }
            }
            case MESA -> {
                int tiers = 2 + (int) (seed & 1L);
                double d = dist(site, px, pz, 0.3);
                double ravine = smooth(1.5, 7.0, here.toStream);
                double rise = 0.0;
                for (int i = 0; i < tiers; i++) {
                    double outline = 1.0 - 0.16 * (double) i * (1.0 + 0.3 * Ops.perlin(seed ^ (long) i, px / 40.0, pz / 40.0));
                    if (d < outline) rise = site.h * (double) (i + 1) / (double) tiers;
                }
                if (rise > 0.0) {
                    double top = site.base + (rise + 0.8 * Ops.perlin(seed, px / 12.0, pz / 12.0)) * ravine;
                    out.ground = Math.max(out.ground, Math.floor(top));
                } else if (d < 1.0 + 10.0 / site.r) {
                    double k = (1.0 + 10.0 / site.r - d) / (10.0 / site.r);
                    out.ground = Math.max(out.ground, site.base + site.h / (double) tiers * 0.4 * k * k * ravine);
                }
            }
            case BUTTE -> {
                double d = dist(site, px, pz, 0.35);
                if (d < 1.0) {
                    double top = site.base + site.h + 0.8 * Ops.perlin(seed, px / 10.0, pz / 10.0);
                    out.ground = Math.max(out.ground, Math.floor(top));
                } else if (d < 1.0 + 8.0 / site.r) {
                    double k = (1.0 + 8.0 / site.r - d) / (8.0 / site.r);
                    out.ground = Math.max(out.ground, site.base + site.h * 0.35 * k * k);
                }
            }
        }
    }

    /**
     * An island in a small river at a point of its water (piece at offset {@code o} of {@code pc}): the island's top
     * over the water's level, or NaN for open water (Rust's None).
     */
    public static double island(long seed, double px, double pz, double d, float[] pc, int o) {
        if (!on("all") || !on("water")) return Double.NaN;
        float half0 = pc[o + Tile.HALF];
        if (half0 < 3.5f || pc[o + Tile.NOTCH] != 0.0f || pc[o + Tile.STEP] > 0.0f || pc[o + Tile.LEVEL] <= 64.5f)
            return Double.NaN;
        double half = half0;
        double n = Ops.fbm(seed ^ 0x15A1L, px, pz, 34.0, 2);
        double w = half * (n - 0.12) * 1.8;
        if (d < Math.min(w, half - 2.0)) return n > 0.3 ? 1.0 : 0.3;
        return Double.NaN;
    }

    /** Crag detail on steep ground, and a fine roughness over all the land, never more than part of {@code room}. */
    public static double crag(long seed, double px, double pz, double slope, double room, double calm) {
        if (!on("all") || !on("rock")) return 0.0;
        double k = smooth(0.12, 0.5, slope);
        double v = 0.0;
        if (k > 0.0) {
            double ridged = 1.0 - 2.0 * Math.abs(Ops.fbm(seed ^ 0xC2A6L, px, pz, 16.0, 2));
            double step = Math.floor(ridged * 3.0) / 3.0;
            v += 7.0 * k * (step < 0.0 ? CRAG_CUT * step : step);
        }
        v += ROUGH0 * calm * Ops.fbm(seed ^ 0xC2A7L, px, pz, ROUGH1, 2) * smooth(0.0, 4.0, room);
        return Ops.clamp(v, -0.4 * room, 0.4 * room);
    }

    /** Cover a site lays (surface.rs `land_cover`, a cover code) at a map point; NaN for none (Rust's None). */
    public static double cover(World world, double px, double pz, double ground) {
        if (!on("all")) return Double.NaN;
        Site[] at = new Site[2];
        sitesAt(world, px, pz, at);
        for (Site site : at) {
            if (site == null || !on(site.kind.family())) continue;
            double d = dist(site, px, pz, 0.4);
            switch (site.kind) {
                case FAN -> {
                    if (Ops.hypot(px - site.level, pz - site.base) < site.r && ground >= 62.4 && ground < 64.0)
                        return Ops.fbm(site.seed ^ 2L, px, pz, 5.0, 1) > 0.3 ? 3.0 : 4.0;
                }
                case OXBOW -> {
                    if (d < 1.3 && ground > site.level) {
                        double n = Ops.fbm(site.seed, px, pz, 6.0, 2);
                        if (n > 0.3) return 6.0;
                        if (n < -0.4) return 1.0;
                    }
                }
                case SPIT -> {
                    double sx = site.x + site.dirX * site.reach, sz = site.z + site.dirZ * site.reach;
                    double along = -((px - sx) * site.dirX + (pz - sz) * site.dirZ);
                    if (along >= -4.0 && along <= site.level + 2.0 && ground >= 62.5 && ground < 65.0)
                        return world.baseAtMap(site.x, site.z).temperature < -0.15f ? 3.0 : 4.0;
                }
                case MARSH -> {
                    if (d < 1.0) {
                        double n = Ops.fbm(site.seed, px, pz, 7.0, 2);
                        return n > 0.15 ? 6.0 : n < -0.35 ? 5.0 : 1.0;
                    }
                }
                case MESA, TOR, OUTCROP, BASALT, ERRATIC, BUTTE, HOODOOS, STACK -> {
                    // (a mesa's broad top keeps its country's ground: only its tiers' faces and skirt are rock)
                    if (site.kind == Kind.MESA && d < 0.62) continue;
                    if (d < 1.6 && ground > site.base + 1.5) return site.kind == Kind.BASALT ? 23.0 : 22.0;
                }
                case SPRING -> {
                    if (d < 2.2) {
                        double n = Ops.fbm(site.seed, px, pz, 4.0, 2);
                        return n > 0.2 ? 3.0 : n < -0.2 ? 6.0 : 1.0;
                    }
                }
                case ICE_TONGUE -> {
                    double dx = px - site.x, dz = pz - site.z;
                    double along = dx * site.dirX + dz * site.dirZ;
                    double across = Math.abs(-dx * site.dirZ + dz * site.dirX);
                    double w = site.r * (1.0 - 0.6 * Ops.clamp(along / site.reach, 0.0, 1.0));
                    if (along >= -site.r && along <= site.reach && across < w) {
                        double crack = Ops.perlin(site.seed, along / 2.5, across / 6.0);
                        return crack > 0.45 ? -1.0 : across < w * 0.45 ? 21.0 : 14.0;
                    }
                }
                case SCOURED -> {
                    if (d < 1.0) {
                        double n = Ops.fbm(site.seed, px, pz, 5.0, 2);
                        return n > 0.1 ? 18.0 : n > -0.3 ? 3.0 : -1.0;
                    }
                }
                default -> {}
            }
        }
        return Double.NaN;
    }

    /** Whether a boulder field's (or an erratic's apron of smaller stones) scatter belongs at a map point. */
    public static float scatter(World world, double px, double pz) {
        if (!on("all") || !on("rock")) return 0.0f;
        Site[] at = new Site[2];
        sitesAt(world, px, pz, at);
        for (Site site : at) {
            if (site == null) continue;
            double d = dist(site, px, pz, 0.5);
            switch (site.kind) {
                case BOULDERS -> {
                    if (d < 1.0) return 0.9f;
                }
                case ERRATIC -> {
                    if (d < 3.0) return 0.25f;
                }
                case TOR, BASALT, OUTCROP -> {
                    if (d < 1.6) return 0.5f;
                }
                default -> {}
            }
        }
        return 0.0f;
    }

    /** All the sites with cells meeting a map square (for the measures and the preview). */
    public static List<Site> sites(World world, double x0, double z0, double x1, double z1) {
        List<Site> out = new ArrayList<>();
        for (int pass = 0; pass < 2; pass++) {
            boolean landmark = pass == 1;
            double size = landmark ? LANDMARK : COMMON;
            for (long cz = (long) Math.floor(z0 / size); cz <= (long) Math.floor(z1 / size); cz++)
                for (long cx = (long) Math.floor(x0 / size); cx <= (long) Math.floor(x1 / size); cx++) {
                    Site s = site(world, landmark, cx, cz);
                    if (s != null) out.add(s);
                }
        }
        return out;
    }
}
