package horizons.ranges.map.caves.deep;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
import horizons.ranges.map.Tile;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.Caves.Chunk;
import horizons.ranges.map.caves.Caves.Kind;
import horizons.ranges.map.caves.Caves.Sense;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Supplier;

/**
 * Port of continents/caves/deep/mod.rs: the deep tier, the fantasy caves (docs/caves.md), under the hand-over band,
 * every block of them between FLOOR and TOP. Each is a site on a grid of CELL-block cells, chosen once from the map
 * over it and kept, wholly inside its own cell, so a chunk asks only the cells it lies in.
 *
 * <ul>
 *   <li><b>Rivers</b> ({@link River}): a tunnel with a channel of still water drawn running, real flowing water at its
 *       cascades, written settled; a spring at its head, a sump at its foot; and (Java only) its {@link Ways}:
 *       passages up to the caves, a sinkhole from the sky.
 *   <li><b>Regions</b> ({@link Region}): lush, crystal and mushroom cave biomes hundreds of blocks across, and copper
 *       works round every trial chamber, restyling vanilla's own caves in them, each (but copper) with a colossal
 *       cavern at its heart ({@link Cavern}). Not sites on the cell grid; the grid keeps the rivers and the rifts.
 *   <li><b>Deep dark rifts</b> ({@link Variants}): only where vanilla's own deep dark lies.
 * </ul>
 *
 * <p>An instance is a deep site (Rust's {@code struct Deep}: a Java class can't hold a nested class of its own name):
 * its kind, its box (inclusive), and its plan.
 */
public final class Deep {
    /** The cells the sites are chosen on (blocks; a tile's 16,384 is a whole number of them). */
    public static final double CELL = 512.0;
    /** The share of cells that hold a site (before the map turns some down). */
    public static final double SHARE = 1.0;
    /** The highest block a deep site sets (under the band's foot, y -8, with a block of rock between). */
    public static final int TOP = -10;
    /** The lowest air or water a deep site makes: vanilla's aquifers hold lava under y -54. */
    public static final int FLOOR = -53;
    /** How far (blocks) every column a site reaches keeps from the sea. */
    public static final float SEA_CLEAR = 48.0f;
    /** How far a site keeps from a trial chamber's start (blocks, besides its own reach), and from an ancient city's. */
    public static final double TRIAL_CLEAR = 100.0;
    public static final double CITY_CLEAR = 64.0 + 128.0;
    /** Water is kept this many blocks off any structure piece's box (it is rock there instead). */
    public static final int DRY_OF_STRUCTURES = 2;

    /** The deep tier's kinds (caves/mod.rs {@code Kind::Deep(n)}). */
    public enum Type {
        RIVER(1, "river"),
        CRYSTAL(2, "crystal"),
        MUSHROOM(3, "mushroom"),
        COPPER(4, "copper"),
        LUSH(5, "lush"),
        DARK(6, "dark");

        public final int code;
        private final String label;

        Type(int code, String label) {
            this.code = code;
            this.label = label;
        }

        public Kind kind() {
            return Kind.deep(code);
        }

        /** Rust's {@code Type::name} (Java's enum {@code name()} is taken). */
        public String label() {
            return label;
        }

        public static final Type[] ALL = values();
    }

    /** What a site puts at a block (Rust's {@code enum Put}: the variant is {@code op}). */
    public record Put(Op op, String block) {
        public enum Op {
            /** This block, whatever is there. */
            SET,
            /** This block where there is air or a fluid (a wall closed, a fluid kept out); the ground left as it is. */
            SEAL,
            /** This block where there is a fluid only (no vanilla water or lava runs into the cave). */
            DAMP,
            /** This block where there is solid ground only (a wall's face lined, a vanilla cave left open). */
            COAT
        }
    }

    /**
     * Rust's {@code Vec<(i32, Put)>}, what a site puts in a column (y and what), in order: parallel arrays, so a column
     * allocates nothing.
     */
    public static final class Puts {
        public int n;
        public int[] y = new int[64];
        public Put.Op[] op = new Put.Op[64];
        public String[] block = new String[64];

        public void clear() {
            n = 0;
        }

        public boolean isEmpty() {
            return n == 0;
        }

        public void add(int at, Put.Op o, String b) {
            if (n == y.length) {
                int m = n * 2;
                y = java.util.Arrays.copyOf(y, m);
                op = java.util.Arrays.copyOf(op, m);
                block = java.util.Arrays.copyOf(block, m);
            }
            y[n] = at;
            op[n] = o;
            block[n] = b;
            n++;
        }

        public void set(int at, String b) {
            add(at, Put.Op.SET, b);
        }

        public void seal(int at, String b) {
            add(at, Put.Op.SEAL, b);
        }

        public void damp(int at, String b) {
            add(at, Put.Op.DAMP, b);
        }

        public void coat(int at, String b) {
            add(at, Put.Op.COAT, b);
        }

        public Put put(int i) {
            return new Put(op[i], block[i]);
        }

        Puts copy() {
            Puts p = new Puts();
            p.n = n;
            p.y = java.util.Arrays.copyOf(y, Math.max(n, 1));
            p.op = java.util.Arrays.copyOf(op, Math.max(n, 1));
            p.block = java.util.Arrays.copyOf(block, Math.max(n, 1));
            return p;
        }
    }

    /** A site's plan (Rust's {@code enum Plan}: a river's or a rift's). */
    public sealed interface Plan permits River, Variants.Rift {
        /** What the plan puts in column x z (y and what), in any order. */
        void column(int x, int z, Puts out);
    }

    public final Type ty;
    public final int[] min;
    public final int[] max;
    public final Plan plan;

    public Deep(Type ty, int[] min, int[] max, Plan plan) {
        this.ty = ty;
        this.min = min;
        this.max = max;
        this.plan = plan;
    }

    /** What the site puts in column x z (y and what), in any order. */
    public void column(int x, int z, Puts out) {
        plan.column(x, z, out);
    }

    boolean covers(int x, int z) {
        return x >= min[0] && x <= max[0] && z >= min[2] && z <= max[2];
    }

    public Caves.Site site() {
        return new Caves.Site(ty.kind(), min[0], min[1], min[2], max[0], max[1], max[2]);
    }

    // ---- small tools --------------------------------------------------------------------------------------------------

    static final double INV53 = 1.0 / (double) (1L << 53);

    public static double unit(long seed, long i, long j, long salt) {
        return (double) (Ops.mix4(seed ^ 0xDEE9_CA7EL, i, j, salt) >>> 11) / (double) (1L << 53);
    }

    /** A hash of a block in [0, 1). */
    public static double hash3(long seed, int x, int y, int z, long salt) {
        long h = Ops.mix(seed ^ 0xB10CL, x, y, z, salt);
        return (double) (h >>> 11) / (double) (1L << 53);
    }

    /** Smooth 3-D value noise (about -1..1), features about {@code period} blocks across. */
    public static double noise3(long seed, double x, double y, double z, double period) {
        x = x / period;
        y = y / period;
        z = z / period;
        double xf = Math.floor(x), yf = Math.floor(y), zf = Math.floor(z);
        long xi = (long) xf, yi = (long) yf, zi = (long) zf;
        double u = fade(x - xf), v = fade(y - yf), w = fade(z - zf);
        long s = seed ^ 0x3D_0153L;
        double x00 = lerp(at(s, xi, yi, zi), at(s, xi + 1, yi, zi), u);
        double x10 = lerp(at(s, xi, yi + 1, zi), at(s, xi + 1, yi + 1, zi), u);
        double x01 = lerp(at(s, xi, yi, zi + 1), at(s, xi + 1, yi, zi + 1), u);
        double x11 = lerp(at(s, xi, yi + 1, zi + 1), at(s, xi + 1, yi + 1, zi + 1), u);
        return lerp(lerp(x00, x10, v), lerp(x01, x11, v), w);
    }

    private static double fade(double t) {
        return t * t * (3.0 - 2.0 * t);
    }

    private static double lerp(double a, double b, double t) {
        return a + (b - a) * t;
    }

    private static double at(long s, long i, long j, long k) {
        return (double) (Ops.mix4(s, i, j, k) >>> 11) / (double) (1L << 52) - 1.0;
    }

    /**
     * {@code noise3} over a box, its lattice's corner values worked out once: the same values, bit for bit, as
     * {@code noise3(seed, x, y, z, period)} for any x y z in the box (outside it, noise3 itself).
     */
    static final class Lattice {
        private final long seed, s;
        private final double period;
        private final long i0, j0, k0;
        private final int ni, nj, nk;
        private final double[] v;

        /** For x in x0..=x1, y in y0..=y1, z in z0..=z1 (the values noise3 is given). */
        Lattice(long seed, double period, double x0, double x1, double y0, double y1, double z0, double z1) {
            this.seed = seed;
            this.period = period;
            this.s = seed ^ 0x3D_0153L;
            i0 = (long) Math.floor(x0 / period);
            j0 = (long) Math.floor(y0 / period);
            k0 = (long) Math.floor(z0 / period);
            ni = (int) ((long) Math.floor(x1 / period) - i0 + 2);
            nj = (int) ((long) Math.floor(y1 / period) - j0 + 2);
            nk = (int) ((long) Math.floor(z1 / period) - k0 + 2);
            v = new double[ni * nj * nk];
            for (int k = 0; k < nk; k++)
                for (int j = 0; j < nj; j++)
                    for (int i = 0; i < ni; i++) v[(k * nj + j) * ni + i] = at(s, i0 + i, j0 + j, k0 + k);
        }

        double noise(double x, double y, double z) {
            double ox = x, oy = y, oz = z;
            x = x / period;
            y = y / period;
            z = z / period;
            double xf = Math.floor(x), yf = Math.floor(y), zf = Math.floor(z);
            long xi = (long) xf, yi = (long) yf, zi = (long) zf;
            long a = xi - i0, b = yi - j0, c = zi - k0;
            if (a < 0 || a + 1 >= ni || b < 0 || b + 1 >= nj || c < 0 || c + 1 >= nk) return noise3(seed, ox, oy, oz, period);
            double u = fade(x - xf), w2 = fade(y - yf), w = fade(z - zf);
            int o = (int) ((c * nj + b) * ni + a), dj = ni, dk = ni * nj;
            double x00 = lerp(v[o], v[o + 1], u);
            double x10 = lerp(v[o + dj], v[o + dj + 1], u);
            double x01 = lerp(v[o + dk], v[o + dk + 1], u);
            double x11 = lerp(v[o + dj + dk], v[o + dj + dk + 1], u);
            return lerp(lerp(x00, x10, w2), lerp(x01, x11, w2), w);
        }
    }

    /** Two octaves of {@code noise3}. */
    public static double fbm3(long seed, double x, double y, double z, double period) {
        return (noise3(seed, x, y, z, period) * 2.0 + noise3(seed ^ 0x55, x, y, z, period * 0.5)) / 3.0;
    }

    /** A block state's name made once and kept (Rust leaks it; Java's strings need no keeping). */
    static String state(String s) {
        return s;
    }

    /** The copper stages, as a block name's prefix ("", "exposed_", ...). */
    public static final String[] STAGES = {"", "exposed_", "weathered_", "oxidized_"};

    /** A copper block's name at a stage (0..4), waxed or not: {@code copper("cut_copper", 2, true)} is
     * "minecraft:waxed_weathered_cut_copper". */
    static String copper(String base, int stage, boolean waxed) {
        return "minecraft:" + (waxed ? "waxed_" : "") + STAGES[Math.min(stage, 3)] + base;
    }

    /** Rust's {@code Rng::int(a, b)}: {@code a + next_u64 % (b - a)}, the remainder unsigned. */
    static long rint(Ops.Rng rng, long a, long b) {
        return a + Long.remainderUnsigned(rng.nextU64(), b - a);
    }

    /** Rust's {@code v as u64} for an f64: saturating, NaN and negatives 0. */
    static long u64(double v) {
        if (!(v > 0.0)) return 0L;
        if (v >= 18446744073709551616.0) return -1L;
        if (v < 9223372036854775808.0) return (long) v;
        return (long) (v - 9223372036854775808.0) ^ Long.MIN_VALUE;
    }

    /** A block position packed in a long (x z 26 bits each, y 12), for the maps the tier keeps by block. */
    public static long key(int x, int y, int z) {
        return ((long) x & 0x3FF_FFFFL) << 38 | ((long) z & 0x3FF_FFFFL) << 12 | (y & 0xFFFL);
    }

    public static int keyX(long k) {
        return (int) (k >> 38);
    }

    public static int keyY(long k) {
        return (int) ((k << 52) >> 52);
    }

    public static int keyZ(long k) {
        return (int) ((k << 26) >> 38);
    }

    /** A site's planned blocks about a chunk (its columns and a ring of {@code pad} round them), for the decoration. */
    static final class Planned {
        final Map<Long, Puts> cols = new HashMap<>();

        Planned(Deep site, int x0, int z0, int pad) {
            for (int z = Math.max(z0 - pad, site.min[2]); z <= Math.min(z0 + 15 + pad, site.max[2]); z++)
                for (int x = Math.max(x0 - pad, site.min[0]); x <= Math.min(x0 + 15 + pad, site.max[0]); x++) {
                    Puts out = new Puts();
                    site.column(x, z, out);
                    if (!out.isEmpty()) cols.put(key(x, 0, z), out);
                }
        }

        /** What the site put at a block (the last put at a height, as the fill does), or null. */
        String at(int x, int y, int z) {
            Puts p = cols.get(key(x, 0, z));
            if (p == null) return null;
            for (int i = p.n - 1; i >= 0; i--) if (p.y[i] == y) return p.block[i];
            return null;
        }

        interface Each {
            void column(int x, int z, Puts puts);
        }

        /** The columns planned in the chunk at x0 z0 (and their puts). */
        void inChunk(int x0, int z0, Each each) {
            for (var e : cols.entrySet()) {
                long k = e.getKey();
                int x = keyX(k), z = keyZ(k);
                if (x >= x0 && x < x0 + 16 && z >= z0 && z < z0 + 16) each.column(x, z, e.getValue());
            }
        }
    }

    /** The six neighbours: offset, and the facing of a thing set on the far side of that neighbour. */
    static final int[][] SIDES = {{0, -1, 0}, {0, 1, 0}, {1, 0, 0}, {-1, 0, 0}, {0, 0, 1}, {0, 0, -1}};
    static final String[] SIDE_NAMES = {"up", "down", "west", "east", "north", "south"};

    private static final ThreadLocal<String[]> WHY = ThreadLocal.withInitial(() -> new String[] {""});

    /** A plan turned down, and why (the census reads it): returns null. */
    static <T> T no(String why) {
        WHY.get()[0] = why;
        return null;
    }

    static int[] add(int[] p, int[] d) {
        return new int[] {p[0] + d[0], p[1] + d[1], p[2] + d[2]};
    }

    // ---- what vanilla puts under a column (its cave biomes, its structures) -------------------------------------------

    /** Vanilla's cave biome at a height under a column of the map (biome_parameters/overworld.json, 26.3). */
    public enum Under {
        LUSH,
        DRIPSTONE,
        SULFUR,
        DEEP_DARK
    }

    /** Vanilla's cave biome at height y under column c, or null for the column's own surface biome. */
    public static Under vanillaUnder(Column c, double y) {
        double depth = ((double) c.ground - y) / 128.0;
        float cont = c.continentalness, ero = c.erosion, weird = c.weirdness, hum = c.humidity;
        // (the deep dark beats the surface entries, depth 1, past depth 1.05 + 5e², e the erosion over -0.375)
        double e = Math.max((double) ero + 0.375, 0.0);
        if (depth > 1.05 + 5.0 * e * e) return Under.DEEP_DARK;
        if (!(depth >= 0.2 && depth <= 0.9)) return null;
        if (cont >= -0.19f && cont <= 0.55f && ero >= 0.45f && weird >= -1.1f && weird <= -0.85f) return Under.SULFUR;
        if (cont >= 0.8f) return Under.DRIPSTONE;
        if (hum >= 0.7f) return Under.LUSH;
        return null;
    }

    /** Java's {@code Random}, for working out where vanilla's random-spread structures start. */
    static final class JavaRandom {
        static final long MASK = (1L << 48) - 1;
        long s;

        JavaRandom(long seed) {
            s = (seed ^ 0x5DEE_CE66DL) & MASK;
        }

        int next(int bits) {
            s = (s * 0x5DEE_CE66DL + 0xBL) & MASK;
            return (int) (s >>> (48 - bits));
        }

        int nextInt(int bound) {
            if ((bound & -bound) == bound) return (int) (((long) bound * (long) next(31)) >> 31);
            while (true) {
                int bits = next(31);
                int val = bits % bound;
                if (bits - val + (bound - 1) >= 0) return val;
            }
        }
    }

    /** The chunk {cx, cz} a random-spread structure set may start in, in region (rx, rz): vanilla's own sum. */
    public static int[] spreadStart(long seed, int spacing, int separation, int salt, int rx, int rz) {
        long s = (long) rx * 341_873_128_712L + (long) rz * 132_897_987_541L + seed + (long) salt;
        JavaRandom r = new JavaRandom(s);
        int limit = spacing - separation;
        int ox = r.nextInt(limit);
        int oz = r.nextInt(limit);
        return new int[] {rx * spacing + ox, rz * spacing + oz};
    }

    /** The middles (block x z) of every start of a random-spread set {spacing, separation, salt} within r of a box. */
    public static List<double[]> spreadStarts(long seed, int[] set, double[] box, double r) {
        int spacing = set[0], separation = set[1], salt = set[2];
        double x0 = box[0], z0 = box[1], x1 = box[2], z1 = box[3];
        double span = spacing * 16;
        int rx0 = (int) Math.floor((x0 - r) / span) - 1, rx1 = (int) Math.floor((x1 + r) / span) + 1;
        int rz0 = (int) Math.floor((z0 - r) / span) - 1, rz1 = (int) Math.floor((z1 + r) / span) + 1;
        List<double[]> out = new ArrayList<>();
        for (int rz = rz0; rz <= rz1; rz++)
            for (int rx = rx0; rx <= rx1; rx++) {
                int[] c = spreadStart(seed, spacing, separation, salt, rx, rz);
                double x = c[0] * 16 + 8, z = c[1] * 16 + 8;
                if (x >= x0 - r && x <= x1 + r && z >= z0 - r && z <= z1 + r) out.add(new double[] {x, z});
            }
        return out;
    }

    /** Trial chambers (structure_sets.json): spacing, separation, salt. */
    public static final int[] TRIAL_CHAMBERS = {34, 12, 94_251_327};
    /** Ancient cities: only where the deep dark lies under the start. */
    public static final int[] ANCIENT_CITIES = {24, 8, 20_083_232};

    private static boolean near(List<double[]> starts, List<double[]> points, double clear, double reach) {
        for (double[] s : starts)
            for (double[] p : points)
                if (Math.hypot(p[0] - s[0], p[1] - s[1]) < clear + reach) return true;
        return false;
    }

    /** Whether a site whose columns lie in {@code bbox} (x0 z0 x1 z1), each within reach of a point, keeps clear of the
     * trial chambers and the ancient cities. */
    public static boolean clearOfStructures(World world, double[] bbox, List<double[]> points, double reach) {
        long seed = world.seed();
        if (near(spreadStarts(seed, TRIAL_CHAMBERS, bbox, TRIAL_CLEAR + reach), points, TRIAL_CLEAR, reach)) return false;
        // an ancient city only where the deep dark lies under its start: a deep, low-erosion column
        List<double[]> cities = new ArrayList<>();
        for (double[] s : spreadStarts(seed, ANCIENT_CITIES, bbox, CITY_CLEAR + reach)) {
            Column c = world.cachedColumn((int) s[0], (int) s[1]);
            if (c.erosion <= -0.3f && (double) c.ground >= 100.0) cities.add(s);
        }
        return !near(cities, points, CITY_CLEAR, reach);
    }

    // ---- the sites ------------------------------------------------------------------------------------------------------

    static final double HALF = Tile.SIZE / 2.0;

    static long cellIndex(double p) {
        return (long) Math.floor((p + HALF) / CELL);
    }

    /** A cell's corner (block x or z). */
    public static double origin(long i) {
        return (double) i * CELL - HALF;
    }

    /** mod.rs {@code reading_only()}: whether this thread only reads built tiles. */
    static boolean readingOnly() {
        return World.readingOnly();
    }

    /**
     * Things chosen once per cell of a seed and shared by every thread (Rust's thread-local and shared caches): each is
     * built once by the first thread to ask, the others wait for it; a choice that read past an unbuilt tile is not
     * kept.
     */
    static final class Kept<T> {
        private record CellKey(long seed, long i, long j) {}

        private static final class Holder<T> {
            volatile boolean done;
            T value;
        }

        interface Choose<T> {
            T choose(long i, long j);
        }

        private final ConcurrentHashMap<CellKey, Holder<T>> map = new ConcurrentHashMap<>();

        T get(World world, long i, long j, Choose<T> choose) {
            CellKey key = new CellKey(world.seed(), i, j);
            Holder<T> h = map.get(key);
            if (h != null && h.done) return h.value;
            if (readingOnly()) return null;
            if (h == null) {
                if (map.size() > 20_000) map.clear();
                h = map.computeIfAbsent(key, k -> new Holder<>());
            }
            synchronized (h) {
                if (h.done) return h.value;
                long missed = World.misses();
                T v = choose.choose(i, j);
                if (World.misses() != missed) return v;
                h.value = v;
                h.done = true;
                return v;
            }
        }
    }

    private static final Kept<Deep> SITES = new Kept<>();

    /** The site of cell (i, j), chosen once (and shared), or null. */
    public static Deep site(World world, long i, long j) {
        return SITES.get(world, i, j, (a, b) -> choose(world, a, b));
    }

    /** The sites whose box meets the box x0 z0 .. x1 z1. */
    public static List<Deep> sitesIn(World world, int x0, int z0, int x1, int z1) {
        List<Deep> out = new ArrayList<>();
        for (long j = cellIndex(z0); j <= cellIndex(z1); j++)
            for (long i = cellIndex(x0); i <= cellIndex(x1); i++) {
                Deep s = site(world, i, j);
                if (s != null && s.max[0] >= x0 && s.min[0] <= x1 && s.max[2] >= z0 && s.min[2] <= z1) out.add(s);
            }
        return out;
    }

    private static Deep choose(World world, long i, long j) {
        return why(world, i, j).site;
    }

    /** A cell's site, or why it has none (Rust's {@code Result<Deep, String>}: one of the two is null). */
    public record Why(Deep site, String error) {}

    /** A cell's site, or why it has none (the preview's census): up to TRIES places in the cell. */
    public static Why why(World world, long i, long j) {
        long seed = world.seed();
        if (unit(seed, i, j, 0) > SHARE) return new Why(null, "share");
        String last = "";
        for (long t = 0; t < TRIES; t++) {
            Why w = attempt(world, i, j, t, false);
            if (w.site != null) return w;
            last = w.error;
        }
        // (Java only: a second round, for a river alone, with vanilla's lush and dripstone caves let about its water, so
        // more of the land holds one)
        for (long t = TRIES; Ways.ON && t < TRIES + LAX_TRIES; t++) {
            Why w = attempt(world, i, j, t, true);
            if (w.site != null) return w;
        }
        return new Why(null, last);
    }

    /** How many places in a cell are tried for its site. */
    public static final long TRIES = 10;
    /** How many more are tried, for a shorter river alone, in a cell with no site after those (Java only). */
    public static final long LAX_TRIES = 10;

    private static Why attempt(World world, long i, long j, long t, boolean lax) {
        long seed = world.seed();
        double ox = origin(i), oz = origin(j);
        double x = ox + CELL * (0.25 + 0.5 * unit(seed, i, j, 1 + 2 * t)), z = oz + CELL * (0.25 + 0.5 * unit(seed, i, j, 2 + 2 * t));
        Column c = world.cachedColumn((int) x, (int) z);
        if (c.toSea < 120.0f || c.ground < 40.0f) return new Why(null, "sea");
        Ops.Rng rng = new Ops.Rng(Ops.mix(seed, i, j, 0xCA7E, t));
        // vanilla's own deep dark under the point: its rifts
        boolean dark = false;
        for (int y = FLOOR + 6; y <= -24; y += 6) dark |= vanillaUnder(c, y) == Under.DEEP_DARK;
        // (the crystal, mushroom, copper and lush caves are regions now (region.rs); the grid keeps the rivers, and the
        // deep dark's rifts; Rust works out `lush` and `volcanic` here and drops them)
        Type ty = dark && rng.f64() < 0.8 && !lax ? Type.DARK : Type.RIVER;
        double pick = rng.f64() * 1.0;
        pick -= 1.0;
        if (!(pick <= 0.0)) return new Why(null, "pick");
        double[] cell = {ox, oz, ox + CELL, oz + CELL};
        WHY.get()[0] = "";
        Plan plan;
        int[][] box;
        switch (ty) {
            case RIVER -> {
                River.Planned p = River.plan(world, rng, new double[] {x, z}, cell, lax);
                plan = p == null ? null : p.river();
                box = p == null ? null : new int[][] {p.min(), p.max()};
            }
            case DARK -> {
                Variants.Planned p = Variants.rift(world, rng, new double[] {x, z}, cell);
                plan = p == null ? null : p.rift();
                box = p == null ? null : new int[][] {p.min(), p.max()};
            }
            default -> {
                return new Why(null, ty.label() + " is a region");
            }
        }
        if (plan == null) {
            String why = WHY.get()[0];
            WHY.get()[0] = "";
            return new Why(null, ty.label() + " plan: " + why);
        }
        int[] min = box[0], max = box[1];
        // the whole box inside the cell (so a chunk need ask only its own cells), clear of the sea
        if (min[0] < ox + 2.0 || max[0] > ox + CELL - 2.0 || min[2] < oz + 2.0 || max[2] > oz + CELL - 2.0)
            return new Why(null, ty.label() + " outside cell");
        for (int[] p : new int[][] {{min[0], min[2]}, {max[0], min[2]}, {min[0], max[2]}, {max[0], max[2]}})
            if (world.cachedColumn(p[0], p[1]).toSea < SEA_CLEAR) return new Why(null, ty.label() + " corner sea");
        // clear of every region's heart (a river may run through a region's caves, not through its cavern)
        for (Region r : Region.regionsIn(world, min[0], min[2], max[0], max[2])) {
            if (r.heart != null) {
                int[][] h = r.heart.bounds();
                int[] a = h[0], b = h[1];
                if (a[0] <= max[0] + 8 && b[0] >= min[0] - 8 && a[2] <= max[2] + 8 && b[2] >= min[2] - 8)
                    return new Why(null, ty.label() + " heart");
            }
        }
        // a river's ways up to the caves and in from the sky (Ways, Java only), inside the cell: its box grown to hold them
        if (plan instanceof River rv) {
            Ways ways = Ways.plan(world, rv, cell);
            rv.ways = ways;
            if (!ways.isEmpty()) {
                int[] b = ways.box;
                min = new int[] {Math.min(min[0], b[0]), min[1], Math.min(min[2], b[1])};
                max = new int[] {Math.max(max[0], b[2]), max[1], Math.max(max[2], b[3])};
            }
        }
        return new Why(new Deep(ty, min, max, plan), null);
    }

    /** Whether every column round a point (a ring of r) is land clear of the sea, and none of vanilla's cave biomes that
     * would clash with ty lies under it between y lo and hi. */
    static boolean groundSuits(World world, Type ty, double[] at, double r, int lo, int hi) {
        return groundSuits(world, ty, at, r, lo, hi, false);
    }

    /** {@link #groundSuits}; {@code lax}, a river lets vanilla's lush and dripstone caves about it. */
    static boolean groundSuits(World world, Type ty, double[] at, double r, int lo, int hi, boolean lax) {
        double x = at[0], z = at[1];
        for (int k = 0; k < 9; k++) {
            double px, pz;
            if (k == 0) {
                px = x;
                pz = z;
            } else {
                double a = (double) k * (2.0 * Math.PI) / 8.0;
                px = x + r * Math.cos(a);
                pz = z + r * Math.sin(a);
            }
            Column c = world.cachedColumn((int) px, (int) pz);
            if (c.toSea < SEA_CLEAR || c.ground < 30.0f) return false;
            for (int y = lo; y <= hi; y += 4) {
                Under under = vanillaUnder(c, y);
                boolean clash = switch (ty) {
                    case LUSH -> under != Under.LUSH && k == 0;
                    case DARK -> false;
                    case COPPER, CRYSTAL -> under == Under.LUSH || under == Under.DEEP_DARK || under == Under.SULFUR;
                    case MUSHROOM -> under != null;
                    case RIVER -> lax ? under == Under.DEEP_DARK || under == Under.SULFUR : under != null;
                };
                if (clash) return false;
            }
        }
        return true;
    }

    // ---- the fill, the decoration, and what the tier tells others ------------------------------------------------------

    private static final ThreadLocal<int[][][]> PIECES = new ThreadLocal<>();

    /** Runs {@code f} with the structure pieces' own boxes about the chunk given (each {ax, ay, az, bx, by, bz}): the
     * deep rivers' water keeps off those. Without it the rivers' water keeps off the chunk's {@code boxes} too. */
    public static <T> T withPieces(int[][] pieces, Supplier<T> f) {
        PIECES.set(new int[][][] {pieces});
        try {
            return f.get();
        } finally {
            PIECES.remove();
        }
    }

    private static final String SETTLE_ENV = System.getenv("RANGES_SETTLE");

    /** The deep tier's blocks in a chunk as it is generated. */
    public static void fill(World world, Chunk chunk) {
        // every block the tier writes is noted, so the settling after can clear what it left hanging
        Settle.Written written = new Settle.Written(chunk.x0, chunk.z0);
        Caves.Set set = chunk.set;
        Chunk inner = new Chunk(chunk.x0, chunk.z0, chunk.minY, chunk.maxY, chunk.look, (x, y, z, b) -> {
            written.put(x, y, z, b);
            set.set(x, y, z, b);
        }, chunk.pour, chunk.boxes);
        fillUnsettled(world, inner);
        // (RANGES_SETTLE=off leaves it unsettled: the faults' baseline, for the probe and the tests; the system property
        // ranges.settle first, for the parity check, which can't set the environment)
        String settle = System.getProperty("ranges.settle");
        if (settle == null) settle = SETTLE_ENV;
        if (settle == null || !settle.trim().equals("off"))
            Settle.settle(chunk, written, Math.max(chunk.minY + 1, FLOOR - 6), topIn(world, chunk));
    }

    /** The highest any site sets (a high river's top, Java only: its first pool at most River.HIGH_MAX, 14 under its top). */
    public static final int HIGH_TOP = River.HIGH_MAX + 14;

    /** The highest the tier sets in a chunk: TOP, or a high river's top over it. */
    private static int topIn(World world, Chunk chunk) {
        int top = TOP;
        for (Deep s : sitesIn(world, chunk.x0, chunk.z0, chunk.x0 + 15, chunk.z0 + 15)) top = Math.max(top, s.max[1]);
        return top;
    }

    static boolean inBoxes(int[][] list, int x, int y, int z) {
        for (int[] b : list)
            if (x >= b[0] && x <= b[3] && y >= b[1] && y <= b[4] && z >= b[2] && z <= b[5]) return true;
        return false;
    }

    /** The chunk's structure boxes, one {min x y z, max x y z} each (Caves.Chunk keeps them six ints a box). */
    static int[][] boxes(Chunk chunk) {
        int[] flat = chunk.boxes;
        int[][] out = new int[flat.length / 6][];
        for (int k = 0; k < out.length; k++) out[k] = java.util.Arrays.copyOfRange(flat, k * 6, k * 6 + 6);
        return out;
    }

    private static int[][] grow(int[][] list) {
        return grow(list, DRY_OF_STRUCTURES);
    }

    private static int[][] grow(int[][] list, int d) {
        int[][] out = new int[list.length][];
        for (int k = 0; k < list.length; k++) {
            int[] b = list[k];
            out[k] = new int[] {b[0] - d, b[1] - d, b[2] - d, b[3] + d, b[4] + d, b[5] + d};
        }
        return out;
    }

    private interface ColumnFn {
        void column(int x, int z, Puts out);
    }

    private record Source(int[] min, int[] max, boolean river, ColumnFn column) {}

    static void fillUnsettled(World world, Chunk chunk) {
        int x0 = chunk.x0, z0 = chunk.z0;
        // the regions' restyling of vanilla's caves first, then the hearts and the sites over it
        Region.restyle(world, chunk);
        List<Cavern> hearts = new ArrayList<>();
        for (Region r : Region.regionsIn(world, x0, z0, x0 + 15, z0 + 15)) {
            Cavern h = r.heart;
            if (h == null) continue;
            int[][] b = h.bounds();
            if (b[0][0] <= x0 + 15 && b[1][0] >= x0 && b[0][2] <= z0 + 15 && b[1][2] >= z0) hearts.add(h);
        }
        List<Deep> sites = sitesIn(world, x0, z0, x0 + 15, z0 + 15);
        if (sites.isEmpty() && hearts.isEmpty()) return;
        // the rivers' structure boxes (the pieces', where given), and those grown by DRY_OF_STRUCTURES for their water;
        // the rest keep off the structures' whole boxes
        int[][][] given = PIECES.get();
        int[][] boxes = boxes(chunk);
        int[][] pieces = given != null ? given[0] : boxes;
        int[][] wetPieces = grow(pieces), wetBoxes = grow(boxes);
        // (without the pieces given, the probes and the parity: the whole boxes, as Horizon)
        int[][] nearPieces = given != null ? grow(pieces, 1) : boxes;
        List<Source> columns = new ArrayList<>();
        for (Cavern h : hearts) {
            int[][] b = h.bounds();
            columns.add(new Source(b[0], b[1], false, h::column));
        }
        for (Deep s : sites) columns.add(new Source(s.min, s.max, s.ty == Type.RIVER, s::column));
        Puts out = new Puts();
        for (Source src : columns) {
            int[] min = src.min, max = src.max;
            boolean river = src.river;
            for (int z = Math.max(z0, min[2]); z <= Math.min(z0 + 15, max[2]); z++)
                for (int x = Math.max(x0, min[0]); x <= Math.min(x0 + 15, max[0]); x++) {
                    out.clear();
                    src.column.column(x, z, out);
                    for (int i = 0; i < out.n; i++) {
                        int y = out.y[i];
                        Put.Op op = out.op[i];
                        String b = out.block[i];
                        // a river keeps off the pieces only (its air and rock a block off them, as its ways: Java only,
                        // RC3: a mineshaft's whole box left the tunnel solid over its water for a hundred blocks); all
                        // else off the whole boxes
                        boolean water = b.startsWith("minecraft:water");
                        boolean keptOff = river ? inBoxes(water ? pieces : nearPieces, x, y, z) : chunk.inStructure(x, y, z);
                        if (y < chunk.minY + 1 || y > chunk.maxY || y > max[1] || keptOff) continue;
                        if (water && inBoxes(river ? wetPieces : wetBoxes, x, y, z)) {
                            op = Put.Op.SET;
                            b = "minecraft:deepslate";
                        }
                        switch (op) {
                            case SET -> chunk.set.set(x, y, z, b);
                            case SEAL -> {
                                Cell c = chunk.look.at(x, y, z);
                                if (c == Cell.AIR || c == Cell.WATER || c == Cell.LAVA) chunk.set.set(x, y, z, b);
                            }
                            case DAMP -> {
                                Cell c = chunk.look.at(x, y, z);
                                if (c == Cell.WATER || c == Cell.LAVA) chunk.set.set(x, y, z, b);
                            }
                            case COAT -> {
                                if (chunk.look.at(x, y, z) == Cell.SOLID) chunk.set.set(x, y, z, b);
                            }
                        }
                    }
                }
        }
        // the rivers' ways (Ways): cut last, through the rock the rivers' shells left
        for (Deep s : sites)
            if (s.plan instanceof River r && r.ways != null) r.ways.fill(chunk, pieces);
    }

    /** Whether a deep river's ways (Ways) open block x y z (in solid ground): for the probes and the tests. */
    public static boolean waysOpen(World world, int x, int y, int z) {
        for (Deep s : sitesIn(world, x, z, x, z))
            if (s.plan instanceof River r && r.ways != null && r.ways.opens(x, y, z)) return true;
        return false;
    }

    /** Whether block x y z lies within r blocks of a deep river's ways (Ways.near): kept clear of vanilla's geodes. */
    public static boolean nearWays(World world, int x, int y, int z, int r) {
        if (!Caves.on("deep")) return false;
        for (Deep s : sitesIn(world, x - r, z - r, x + r, z + r))
            if (s.plan instanceof River rv && rv.ways != null && rv.ways.near(x, y, z, r)) return true;
        return false;
    }

    /** Whether column x z is the mouth of a deep river's sinkhole (Ways): the detail leaves it open and bare. */
    public static boolean entrance(World world, int x, int z) {
        if (!Caves.on("deep")) return false;
        for (Deep s : sitesIn(world, x, z, x, z))
            if (s.plan instanceof River r && r.ways != null && r.ways.mouth(x, z)) return true;
        return false;
    }

    /** The deep tier's decoration in the chunk at x0 z0: what sits on its finished walls. */
    public static void decorate(World world, int x0, int z0, Caves.Look look, List<Placed> plan) {
        for (Deep s : sitesIn(world, x0, z0, x0 + 15, z0 + 15))
            if (s.plan instanceof Variants.Rift p) p.decorate(s, x0, z0, look, plan);
        Variants.fringe(world, x0, z0, look, plan);
    }

    /** The deep tier's volumes within r of x z. */
    public static List<Caves.Site> sitesNear(World world, int x, int z, int r) {
        List<Caves.Site> out = new ArrayList<>();
        for (Deep s : sitesIn(world, x - r, z - r, x + r, z + r)) out.add(s.site());
        for (Region g : Region.regionsIn(world, x - r, z - r, x + r, z + r)) {
            double e = g.reach();
            out.add(new Caves.Site(g.style.ty().kind(), (int) Math.floor(g.c[0] - e), FLOOR, (int) Math.floor(g.c[1] - e),
                    (int) Math.ceil(g.c[0] + e), TOP, (int) Math.ceil(g.c[1] + e)));
        }
        return out;
    }

    /** A planned block and its kind (Rust's {@code (&'static str, Kind)}). */
    public record Block(String block, Kind kind) {}

    /** The planned block at x y z (the preview's: no vanilla caves, and a seal shown as the block it would set), or
     * null. */
    public static Block block(World world, int x, int y, int z) {
        if (y > HIGH_TOP) return null;
        Puts out = new Puts();
        for (Region r : Region.regionsIn(world, x, z, x, z)) {
            Cavern h = r.heart;
            if (h == null) continue;
            int[][] b = h.bounds();
            if (x < b[0][0] || x > b[1][0] || z < b[0][2] || z > b[1][2] || y < b[0][1] || y > b[1][1]) continue;
            out.clear();
            h.column(x, z, out);
            for (int i = out.n - 1; i >= 0; i--) if (out.y[i] == y) return new Block(out.block[i], r.style.ty().kind());
        }
        for (Deep s : sitesIn(world, x, z, x, z)) {
            if (y < s.min[1] || y > s.max[1] || !s.covers(x, z)) continue;
            out.clear();
            s.column(x, z, out);
            // the last put at a height wins, as in the fill; the ways (Ways) cut after
            if (s.plan instanceof River r && r.ways != null && r.ways.opens(x, y, z)) return new Block("minecraft:cave_air", s.ty.kind());
            for (int i = out.n - 1; i >= 0; i--) if (out.y[i] == y) return new Block(out.block[i], s.ty.kind());
        }
        return null;
    }

    /** The deep tier's sense about column x z: the rivers' cascades (falls), their pools (lakes). */
    public static void sense(World world, int x, int z, Sense sense) {
        int r = Caves.SENSE_REACH;
        for (Deep s : sitesIn(world, x - r, z - r, x + r, z + r))
            if (s.plan instanceof River p) p.sense(x, z, r, sense);
        // a heart's lake
        for (Region g : Region.regionsIn(world, x - r, z - r, x + r, z + r)) {
            Cavern h = g.heart;
            if (h != null && h.lake != null) {
                int l = h.lake;
                double reach = 0.6 * Math.min(h.a[0], h.a[1]);
                if (Math.hypot(h.c[0] - x, h.c[1] - z) < reach + r)
                    sense.lakes.add(new Caves.Lake((float) h.c[0], (float) l + 1.0f, (float) h.c[1], (float) reach));
            }
        }
    }

    /** A deep river's channel at a column: its water level and current (Rust's {@code (i32, [f32; 2])}). */
    public record Channel(int level, float currentX, float currentZ) {}

    /** The deep river's channel at column x z, if one holds it (else null). */
    public static Channel channel(World world, int x, int z) {
        for (Deep s : sitesIn(world, x, z, x, z))
            if (s.plan instanceof River p && s.covers(x, z)) {
                Channel c = p.channel(x, z);
                if (c != null) return c;
            }
        return null;
    }

    /** Whether a deep river runs anywhere in the box x0 z0 .. x1 z1. */
    public static boolean riversIn(World world, int x0, int z0, int x1, int z1) {
        for (Deep s : sitesIn(world, x0, z0, x1, z1)) if (s.ty == Type.RIVER) return true;
        return false;
    }

    /** The running water's current at block x y z (blocks a second, {east, south}), if a deep river's channel holds
     * it (else null). */
    public static float[] current(World world, int x, int y, int z) {
        if (y > HIGH_TOP) return null;
        for (Deep s : sitesIn(world, x, z, x, z))
            if (s.plan instanceof River p && s.covers(x, z)) {
                float[] c = p.current(x, y, z);
                if (c != null) return c;
            }
        return null;
    }
}
