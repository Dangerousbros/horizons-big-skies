package horizons.ranges.map.caves.upper;

import static horizons.ranges.map.caves.upper.Upper.AIR;
import static horizons.ranges.map.caves.upper.Upper.COVER;
import static horizons.ranges.map.caves.upper.Upper.FLOOR_MIN;
import static horizons.ranges.map.caves.upper.Upper.OVERCUT;
import static horizons.ranges.map.caves.upper.Upper.WATER;
import static horizons.ranges.map.caves.upper.Upper.add;
import static horizons.ranges.map.caves.upper.Upper.hash;
import static horizons.ranges.map.caves.upper.Upper.unit;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ecology;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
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
import java.util.List;

/**
 * Port of continents/caves/upper/desert.rs: desert caves (research/biome-synergy.md part B; docs/caves-upper.md 0d).
 * Under a regional share of the arid country ({@link #province}: desert and badlands, away from water and the sea):
 * <ul>
 *   <li><b>Sandy galleries</b>: a wind-cut network on one level about 30 under the ground, its floor drifted with sand
 *       up its sides; walls and roof sandstone in level bands (red sandstone and terracotta under badlands).
 *   <li><b>Dune chambers</b> where the cells pick them: domes with dunes on their floor, and tafoni in their walls.
 *   <li><b>Cactus pits</b>: sunken sandy bowls open to the sky, cacti, dead bushes and bones in them.
 *   <li><b>Oases</b>: under the desert (not badlands), a dome lit through a skylight straight over its pool, the pool
 *       sealed, a spring falling into it, grass and sugar cane on its banks, and palms of jungle log.
 * </ul>
 * Sand never stands over air. No chest, loot, spawner or mob: blocks only.
 */
public final class Desert {
    private Desert() {}

    /** The galleries' network: a passage where a slow noise runs within NET of zero, at NET_SCALE. */
    private static final double NET = 0.06;
    private static final double NET_SCALE = 90.0;
    /** The gallery level: this many under the lowest ground about. */
    private static final double DEPTH = 30.0;
    /** The dune chambers' cells (blocks) and the share of them that hold one. */
    public static final int CHAMBER_CELL = 80;
    private static final double CHAMBER_SHARE = 0.5;
    /** The cactus pits' cells and share. */
    public static final int PIT_CELL = 176;
    private static final double PIT_SHARE = 0.55;
    /** The oases' cells and share. */
    public static final int OASIS_CELL = 640;
    private static final double OASIS_SHARE = 0.8;

    private static final Mat SAND = Mat.of("minecraft:sand");
    private static final Mat RED_SAND = Mat.of("minecraft:red_sand");
    private static final Mat SANDSTONE = Mat.of("minecraft:sandstone");
    private static final Mat RED_SANDSTONE = Mat.of("minecraft:red_sandstone");

    /** How much of the desert cave country a column is in (0 to 1; over 0.5 the caves run under it). */
    public static double province(World world, int x, int z, Column c) {
        if (c.water > Column.DRY || c.toWater < 12.0f || c.toSea < 48.0f || c.peak == 2 || c.ground < 66.0f) return 0.0;
        double a = Ecology.aridity(c);
        if (a <= 0.0) return 0.0;
        double r = Ops.fbm(world.seed() ^ 0xDE51L, (double) x, (double) z, 2000.0, 2);
        return Ops.smooth(-0.4, -0.2, r) * Ops.smooth(0.0, 0.05, a) * Ops.smooth(66.0, 72.0, (double) c.ground) * Ops.smooth(12.0, 24.0, (double) c.toWater);
    }

    /** Whether a column is badlands (the red palette) rather than desert. */
    public static boolean red(World world, int x, int z, Column c) {
        int b = Caves.inputs().surface(world, x, z, c);
        return b >= 0 && (b == Ecology.B.BADLANDS.ordinal() || b == Ecology.B.WOODED_BADLANDS.ordinal() || b == Ecology.B.ERODED_BADLANDS.ordinal());
    }

    /** The galleries' level at column x z (their floor): DEPTH under the lowest ground about, wandering a little. */
    public static double level(World world, int x, int z) {
        double low = Double.MAX_VALUE;
        int[][] at = {{0, 0}, {20, 0}, {-20, 0}, {0, 20}, {0, -20}};
        for (int[] d : at) low = Math.min(low, (double) Caves.column(world, x + d[0], z + d[1]).ground);
        return Math.floor(low - DEPTH + 4.0 * Ops.fbm(world.seed() ^ 0xDE52L, (double) x, (double) z, 180.0, 2));
    }

    /**
     * The galleries' network at x z: how far in from a passage's edge (1 on its middle line, 0 at its wall, under 0
     * outside), or NaN away from any.
     */
    private static double net(long seed, int x, int z) {
        double fx = x, fz = z;
        double warp = 40.0 * Ops.fbm(seed ^ 0xDE61L, fx, fz, 220.0, 1);
        double n = Math.abs(Ops.fbm(seed ^ 0xDE60L, fx + warp, fz - warp, NET_SCALE, 2));
        if (n >= NET * 1.4 || Ops.fbm(seed ^ 0xDE62L, fx, fz, 320.0, 1) < -0.2) return Double.NaN;
        return 1.0 - n / NET;
    }

    /** A dune chamber: middle, radius, height, floor; under badlands the red palette. */
    public record Chamber(double x, double z, double r, double h, double floor, boolean red) {}

    /** A cactus pit: middle, radius, depth, the ground at its middle. */
    public record Pit(double x, double z, double r, double depth, double ground, boolean red) {}

    /**
     * An oasis: its dome (middle, radius, height, floor: the pool's water top is at floor - 1), its pool {x z radius
     * depth}, its skylight {x z radius: over the pool}, and its palms {x z height, lean x z}.
     */
    public record Oasis(double x, double z, double r, double h, double floor, double[] pool, double[] sky, int[][] palms) {
        /** The dome's floor at x z and how far out (0 to 1): {floor, d}, or null. */
        double[] floorAt(long seed, double fx, double fz) {
            double wobble = 1.0 + 0.12 * Ops.perlin(seed ^ 0xDE80L, fx / 9.0, fz / 9.0);
            double d = Ops.hypot(fx - x, fz - z) / (r * wobble);
            if (d >= 1.25) return null;
            boolean lawn = Ops.hypot(fx - pool[0], fz - pool[1]) < pool[2] + 6.0;
            double f = lawn ? floor : floor + Math.floor(1.5 * d * d);
            return new double[] {f, d};
        }
    }

    public static Chamber chamberIn(World world, int i, int j) {
        long s = world.seed();
        if (unit(s, i, j, 0xD1) > CHAMBER_SHARE) return null;
        double x = (double) (i * CHAMBER_CELL) + 16.0 + unit(s, i, j, 0xD2) * (double) (CHAMBER_CELL - 32);
        double z = (double) (j * CHAMBER_CELL) + 16.0 + unit(s, i, j, 0xD3) * (double) (CHAMBER_CELL - 32);
        int bx = (int) x, bz = (int) z;
        Column c = Caves.column(world, bx, bz);
        if (province(world, bx, bz, c) < 0.5) return null;
        double u = unit(s, i, j, 0xD4);
        double r = 8.0 + 7.0 * u;
        double floor = level(world, bx, bz) - 3.0;
        double low = c.ground;
        for (int k = 0; k < 8; k++) {
            double a = (double) k * (Math.PI / 4.0);
            low = Math.min(low, (double) Caves.column(world, bx + (int) (Math.cos(a) * r), bz + (int) (Math.sin(a) * r)).ground);
        }
        double h = Math.min(8.0 + 6.0 * unit(s, i, j, 0xD5), low - COVER - 2.0 - floor);
        boolean red = red(world, bx, bz, c);
        return h >= 6.0 && floor >= FLOOR_MIN + 4.0 ? new Chamber(x, z, r, h, floor, red) : null;
    }

    /**
     * Gentle, dry ground all round x z out to reach: no water within 16 (none at all at it), the sea far, no volcano,
     * the slope easy and the ground within rise of its middle's. The ground at the middle, if so (else NaN).
     */
    private static double rim(World world, double x, double z, double reach, double rise) {
        Column c = Caves.column(world, (int) x, (int) z);
        if (c.water > Column.DRY || c.toWater < 16.0f || c.toSea < 64.0f || c.peak == 2 || c.slope > 0.3f) return Double.NaN;
        double g = c.ground;
        for (int k = 0; k < 12; k++) {
            double a = (double) k * (2.0 * Math.PI) / 12.0;
            for (double f : new double[] {0.5, 1.0}) {
                Column n = Caves.column(world, (int) (x + Math.cos(a) * reach * f), (int) (z + Math.sin(a) * reach * f));
                if (n.water > Column.DRY || n.toWater < 10.0f || n.peak == 2 || n.slope > 0.35f || Math.abs((double) n.ground - g) > rise) return Double.NaN;
            }
        }
        return g;
    }

    public static Pit pitIn(World world, int i, int j) {
        long s = world.seed();
        if (unit(s, i, j, 0xE1) > PIT_SHARE) return null;
        double x = (double) (i * PIT_CELL) + 30.0 + unit(s, i, j, 0xE2) * (double) (PIT_CELL - 60);
        double z = (double) (j * PIT_CELL) + 30.0 + unit(s, i, j, 0xE3) * (double) (PIT_CELL - 60);
        Column c = Caves.column(world, (int) x, (int) z);
        if (province(world, (int) x, (int) z, c) < 0.6) return null;
        double u = unit(s, i, j, 0xE4);
        double r = 6.0 + 6.0 * u, depth = 4.0 + 4.0 * unit(s, i, j, 0xE5);
        double ground = rim(world, x, z, r + 4.0, 4.0);
        if (Double.isNaN(ground)) return null;
        return new Pit(x, z, r, depth, ground, red(world, (int) x, (int) z, c));
    }

    private static final class OasisCache {
        final long[] seeds = new long[64];
        final int[] is = new int[64], js = new int[64];
        final Oasis[] oases = new Oasis[64];
        int n;
    }

    private static final ThreadLocal<OasisCache> OASES = ThreadLocal.withInitial(OasisCache::new);

    /** Forgets this thread's oases and bands' chunk (a check that swaps the inputs between runs). */
    public static void forget() {
        OASES.get().n = 0;
        BANDS.get().near = null;
    }

    public static Oasis oasisIn(World world, int i, int j) {
        long seed = world.seed();
        OasisCache cache = OASES.get();
        for (int k = 0; k < cache.n; k++) {
            if (cache.seeds[k] == seed && cache.is[k] == i && cache.js[k] == j) return cache.oases[k];
        }
        Oasis o = makeOasis(world, i, j);
        if (cache.n >= 64) {
            System.arraycopy(cache.seeds, 1, cache.seeds, 0, 63);
            System.arraycopy(cache.is, 1, cache.is, 0, 63);
            System.arraycopy(cache.js, 1, cache.js, 0, 63);
            System.arraycopy(cache.oases, 1, cache.oases, 0, 63);
            cache.n = 63;
        }
        cache.seeds[cache.n] = seed;
        cache.is[cache.n] = i;
        cache.js[cache.n] = j;
        cache.oases[cache.n] = o;
        cache.n++;
        return o;
    }

    private static Oasis makeOasis(World world, int i, int j) {
        long s = world.seed();
        if (unit(s, i, j, 0xF0) > OASIS_SHARE) return null;
        // (up to four places in the cell, the first that holds)
        for (long t = 0; t < 8; t++) {
            double x = (double) (i * OASIS_CELL) + 120.0 + unit(s, i, j, 0xF1 + 8 * t) * (double) (OASIS_CELL - 240);
            double z = (double) (j * OASIS_CELL) + 120.0 + unit(s, i, j, 0xF2 + 8 * t) * (double) (OASIS_CELL - 240);
            Column c = Caves.column(world, (int) x, (int) z);
            if (province(world, (int) x, (int) z, c) < 0.5 || red(world, (int) x, (int) z, c)) continue;
            double r = 15.0 + 9.0 * unit(s, i, j, 0xF3 + 8 * t);
            double h = 14.0 + 4.0 * unit(s, i, j, 0xF4 + 8 * t);
            // the dome under the lowest ground round it, COVER under
            double low = c.ground;
            boolean dry = true;
            for (int k = 0; k < 16; k++) {
                double a = (double) k * (2.0 * Math.PI) / 16.0;
                for (double f : new double[] {0.6, 1.0, 1.3}) {
                    Column n = Caves.column(world, (int) (x + Math.cos(a) * r * f), (int) (z + Math.sin(a) * r * f));
                    low = Math.min(low, (double) n.ground);
                    dry &= n.water <= Column.DRY && n.toWater >= 12.0f && n.peak != 2;
                }
            }
            if (!dry) continue;
            double floor = Math.floor(low - COVER - h);
            if (floor < FLOOR_MIN + 6.0) continue;
            // the pool off the dome's middle, the skylight over it where the ground above is gentle
            double a = unit(s, i, j, 0xF5 + 8 * t) * (2.0 * Math.PI);
            double pr = Math.max(r * (0.28 + 0.1 * unit(s, i, j, 0xF7 + 8 * t)), 5.5);
            double px = x + Math.cos(a) * r * 0.25, pz = z + Math.sin(a) * r * 0.25;
            double sx = px + Math.cos(a) * pr * 0.25, sz = pz + Math.sin(a) * pr * 0.25;
            double sr = Math.min(3.5 + 1.5 * unit(s, i, j, 0xF6 + 8 * t), pr * 0.75 - 1.0);
            if (Double.isNaN(rim(world, sx, sz, sr + 4.0, 4.0))) continue;
            double depth = 2.0 + Math.floor(unit(s, i, j, 0xF8 + 8 * t) * 2.0);
            // palms round the pool, leaning over it
            int n = 3 + (int) (unit(s, i, j, 0xF9) * 5.0);
            int[][] palms = new int[n][];
            for (int k = 0; k < n; k++) {
                double b = unit(s, i, j, 0x100 + k) * 0.6 + (double) k * (2.0 * Math.PI) / (double) n;
                double d = pr + 1.5 + 3.0 * unit(s, i, j, 0x110 + k);
                int bx = (int) Math.floor(px + Math.cos(b) * d), bz = (int) Math.floor(pz + Math.sin(b) * d);
                int height = 5 + (int) (unit(s, i, j, 0x120 + k) * 5.0);
                int lx, lz;
                if (Math.abs(Math.cos(b)) > Math.abs(Math.sin(b))) {
                    lx = -((int) Math.signum(Math.cos(b)));
                    lz = 0;
                } else {
                    lx = 0;
                    lz = -((int) Math.signum(Math.sin(b)));
                }
                palms[k] = new int[] {bx, bz, height, lx, lz};
            }
            return new Oasis(x, z, r, h, floor, new double[] {px, pz, pr, depth}, new double[] {sx, sz, sr}, palms);
        }
        return null;
    }

    /** The desert's shapes about one chunk. */
    public static final class Near {
        public final List<Chamber> chambers = new ArrayList<>();
        public final List<Pit> pits = new ArrayList<>();
        public final List<Oasis> oases = new ArrayList<>();
        /** Whether the desert caves lie about the chunk at all. */
        public final boolean any;

        Near(boolean any) {
            this.any = any;
        }
    }

    private static final int[][] ANY = {{0, 0}, {15, 0}, {0, 15}, {15, 15}, {8, 8}, {-40, 8}, {56, 8}, {8, -40}, {8, 56}};

    /**
     * Whether column x z ({@code c}) may hold the desert caves' band ({@code desert}) or an oasis's ({@code oasis}),
     * without {@link #near}'s look at the columns round its chunk: false where {@link #bands} can't give it (the
     * desert's band wants the column's own province over 0.5; an oasis's, a dome over the column, from the cells
     * near reads). A cheap first look for {@code /locate}; true says nothing. {@code oases} keeps the cells' oases
     * for one search (a search goes round its cells many times, more than the thread's own cache holds).
     */
    public static boolean mayHold(World world, int x, int z, Column c, boolean desert, boolean oasis,
            java.util.Map<Long, java.util.Optional<Oasis>> oases) {
        if (desert && province(world, x, z, c) > 0.5) return true;
        if (oasis) {
            int[] cl = cells(x & ~15, z & ~15, OASIS_CELL, 40);
            double fx = (double) x + 0.5, fz = (double) z + 0.5;
            for (int j = cl[2]; j <= cl[3]; j++)
                for (int i = cl[0]; i <= cl[1]; i++) {
                    int ci = i, cj = j;
                    Oasis o = oases.computeIfAbsent((long) i << 32 | (j & 0xFFFFFFFFL),
                            k -> java.util.Optional.ofNullable(oasisIn(world, ci, cj))).orElse(null);
                    if (o == null) continue;
                    double[] fd = o.floorAt(world.seed(), fx, fz);
                    if (fd != null && fd[1] < 1.05) return true;
                }
        }
        return false;
    }

    public static Near near(World world, int x0, int z0) {
        boolean any = false;
        for (int[] d : ANY) {
            if (province(world, x0 + d[0], z0 + d[1], Caves.column(world, x0 + d[0], z0 + d[1])) > 0.3) {
                any = true;
                break;
            }
        }
        Near out = new Near(any);
        if (!any) return out;
        {
            int[] c = cells(x0, z0, CHAMBER_CELL, 20);
            for (int j = c[2]; j <= c[3]; j++) {
                for (int i = c[0]; i <= c[1]; i++) {
                    Chamber ch = chamberIn(world, i, j);
                    if (ch != null) out.chambers.add(ch);
                }
            }
        }
        {
            int[] c = cells(x0, z0, PIT_CELL, 20);
            for (int j = c[2]; j <= c[3]; j++) {
                for (int i = c[0]; i <= c[1]; i++) {
                    Pit p = pitIn(world, i, j);
                    if (p != null) out.pits.add(p);
                }
            }
        }
        {
            int[] c = cells(x0, z0, OASIS_CELL, 40);
            for (int j = c[2]; j <= c[3]; j++) {
                for (int i = c[0]; i <= c[1]; i++) {
                    Oasis o = oasisIn(world, i, j);
                    if (o != null && Math.abs(o.x() - (double) (x0 + 8)) < o.r() * 1.3 + 30.0 && Math.abs(o.z() - (double) (z0 + 8)) < o.r() * 1.3 + 30.0) {
                        out.oases.add(o);
                    }
                }
            }
        }
        return out;
    }

    private static int[] cells(int x0, int z0, int cell, int reach) {
        return new int[] {Math.floorDiv(x0 - reach, cell), Math.floorDiv(x0 + 16 + reach, cell), Math.floorDiv(z0 - reach, cell), Math.floorDiv(z0 + 16 + reach, cell)};
    }

    /**
     * A pile on a floor at lo up to under top: a core, then a skin of sand {@code skin} deep (one integer split between
     * them, so no gap opens under the sand).
     */
    private static void pile(double lo, double top, double skin, Mat core, Mat sand, List<Span> out) {
        lo = Math.floor(lo);
        top = Math.floor(top);
        if (top <= lo) return;
        double split = Math.max(top - skin, lo);
        add(out, lo, split, Mode.FILL, core, Kind.DESERT);
        add(out, split, top, Mode.FILL, sand, Kind.DESERT);
    }

    /** The walls, the sand and the sandstone: the desert's, or under badlands the red sandstone and terracotta's. */
    private static Mat[] palette(boolean red) {
        return red ? new Mat[] {Mat.RED_WALL, RED_SAND, RED_SANDSTONE} : new Mat[] {Mat.SAND_WALL, SAND, SANDSTONE};
    }

    /** The desert's spans in column x z. */
    public static void column(World world, Near near, int x, int z, Column c, List<Span> out) {
        if (!near.any) return;
        int from = out.size();
        shapes(world, near, x, z, c, out);
        if (out.size() > from) support(out, from);
    }

    private static boolean cut(List<Span> out, int y) {
        for (Span s : out) if (s.mode() == Mode.CUT && s.mat().equals(AIR) && y >= s.lo() && y < s.hi()) return true;
        return false;
    }

    private static boolean filled(List<Span> out, int y) {
        for (Span s : out) if (s.mode() == Mode.FILL && !s.mat().equals(AIR) && y >= s.lo() && y < s.hi()) return true;
        return false;
    }

    /**
     * Sand that would hang over air (two of the shapes overlapping in a column, one's floor over the other's cut): a
     * sand floor's block there turned to sandstone, a pile's taken away.
     */
    private static void support(List<Span> out, int from) {
        int k = from;
        while (k < out.size()) {
            Span s = out.get(k);
            boolean sand = s.mat().equals(SAND) || s.mat().equals(RED_SAND);
            if (!sand || !(s.mode() == Mode.FILL || s.mode() == Mode.LINE)) {
                k++;
                continue;
            }
            // the first y of the span that hangs: everything from it up goes (a fill) or turns to sandstone (a line)
            int y = Integer.MIN_VALUE;
            for (int q = s.lo(); q < s.hi(); q++) {
                if (cut(out, q - 1) && !filled(out, q - 1) && (s.mode() == Mode.FILL || !cut(out, q))) {
                    y = q;
                    break;
                }
            }
            if (y == Integer.MIN_VALUE) {
                k++;
                continue;
            }
            out.set(k, out.get(k).withHi(y));
            if (s.mode() == Mode.LINE) {
                String stone = s.mat().equals(RED_SAND) ? "minecraft:red_sandstone" : "minecraft:sandstone";
                out.add(new Span(y, y + 1, Mode.LINE, Mat.of(stone), s.kind()));
                if (y + 1 < s.hi()) out.add(s.withLo(y + 1));
            }
            if (out.get(k).hi() <= out.get(k).lo()) out.remove(k);
            else k++;
        }
    }

    private static void shapes(World world, Near near, int x, int z, Column c, List<Span> out) {
        long seed = world.seed();
        double ground = c.ground;
        double fx = (double) x + 0.5, fz = (double) z + 0.5;
        double p = province(world, x, z, c);
        Mat[] pal = palette(p > 0.3 && red(world, x, z, c));
        Mat wall = pal[0], sand = pal[1], sandstone = pal[2];
        Kind k = Kind.DESERT;
        // (no gallery or dune chamber through an oasis's pool or its banks: they may open into its dome)
        boolean garden = false;
        for (Oasis o : near.oases) garden |= Ops.hypot(fx - o.pool()[0], fz - o.pool()[1]) < o.pool()[2] + 9.0;
        // the galleries
        if (p > 0.5 && !garden) {
            double q = net(seed, x, z);
            if (!Double.isNaN(q)) {
                double floor = level(world, x, z);
                double top = floor + 3.0 + 3.5 * Math.sqrt(Math.max(q, 0.0));
                if (floor >= FLOOR_MIN && top <= ground - COVER - 4.0) {
                    if (q > 0.0) {
                        // a wind-cut gallery: its roof arched, sand drifted up its sides
                        double roof = top + 0.6 * Ops.perlin(seed ^ 0xDE63L, fx / 5.0, fz / 5.0);
                        add(out, floor, roof, Mode.CUT, AIR, k);
                        double drift = (1.0 - q) * 2.2 + 0.6 * Ops.perlin(seed ^ 0xDE64L, fx / 3.0, fz / 7.0);
                        pile(floor, floor + Math.max(drift, 0.0), 9.0, sand, sand, out);
                        add(out, floor - 1.0, floor, Mode.LINE, sand, k);
                        add(out, floor - 3.0, floor - 1.0, Mode.LINE, sandstone, k);
                        add(out, Math.floor(roof), roof + 2.0, Mode.LINE, wall, k);
                        // tafoni: hollows in the wall's foot
                        if (q < 0.2 && Ops.perlin(seed ^ 0xDE65L, fx / 4.0, fz / 4.0) > 0.35) add(out, floor + 1.0, floor + 3.0, Mode.CUT, AIR, k);
                    } else {
                        // the wall: the country's own rock, banded
                        add(out, floor - 3.0, floor + 9.0, Mode.LINE, wall, k);
                    }
                }
            }
        }
        // the dune chambers
        if (!garden) {
            for (Chamber ch : near.chambers) {
                Mat[] cp = palette(ch.red());
                Mat cwall = cp[0], csand = cp[1], csandstone = cp[2];
                double wobble = 1.0 + 0.15 * Ops.perlin(seed ^ 0xDE70L, fx / 7.0, fz / 7.0);
                double d = Ops.hypot(fx - ch.x(), fz - ch.z()) / (ch.r() * wobble);
                if (d >= 1.25) continue;
                if (d < 1.0) {
                    double roof = ch.floor() + ch.h() * Math.sqrt(1.0 - d * d) + 1.0 * Ops.perlin(seed ^ 0xDE71L, fx / 6.0, fz / 6.0);
                    add(out, ch.floor(), roof, Mode.CUT, AIR, k);
                    // dunes: ridged crests across the floor, a sandstone core under a skin of sand
                    double ridge = 1.0 - Math.abs(Ops.perlin(seed ^ 0xDE72L, fx / 11.0 + 0.4 * Ops.perlin(seed ^ 0xDE73L, fx / 23.0, fz / 23.0), fz / 17.0));
                    double dune = 4.5 * (ridge * ridge * ridge) * (1.0 - d * d) + 1.2 * d * d;
                    pile(ch.floor(), ch.floor() + dune, 2.0, csandstone, csand, out);
                    add(out, ch.floor() - 1.0, ch.floor(), Mode.LINE, csand, k);
                    add(out, ch.floor() - 3.0, ch.floor() - 1.0, Mode.LINE, csandstone, k);
                    add(out, Math.floor(roof), roof + 2.0, Mode.LINE, cwall, k);
                } else {
                    add(out, ch.floor() - 3.0, ch.floor() + ch.h() * 0.6 + 2.0, Mode.LINE, cwall, k);
                    // tafoni at the wall's foot
                    if (Ops.perlin(seed ^ 0xDE74L, fx / 3.0, fz / 3.0) > 0.3 && d < 1.12) {
                        double y = ch.floor() + 1.0 + Math.floor(2.0 * hash(seed, x, 7, z));
                        add(out, y, y + 2.0, Mode.CUT, AIR, k);
                    }
                }
            }
        }
        // the cactus pits
        for (Pit pt : near.pits) {
            Mat[] pp = palette(pt.red());
            Mat psand = pp[1], psandstone = pp[2];
            double wobble = 1.0 + 0.15 * Ops.perlin(seed ^ 0xDE75L, fx / 5.0, fz / 5.0);
            double d = Ops.hypot(fx - pt.x(), fz - pt.z()) * wobble;
            if (d >= pt.r() + 2.0) continue;
            double t = Math.min(d / pt.r(), 1.0);
            // a bowl: deepest in its middle, its sides at the sand's slope, its rim softened into the ground
            double sag = pt.depth() * (1.0 - t * t) + 1.0 * (1.0 - Ops.smooth(pt.r(), pt.r() + 2.0, d));
            double top = Math.floor(Math.min(pt.ground() - sag, ground));
            add(out, top, ground + OVERCUT, Mode.CUT, AIR, k);
            add(out, top - 1.0, top, Mode.LINE, psand, k);
            // (sandstone 9 deep: the surface's sand is painted on stone, and none is left under the pit to hang)
            add(out, top - 10.0, top - 1.0, Mode.LINE, psandstone, k);
        }
        // the oases
        for (Oasis o : near.oases) oasisColumn(seed, o, x, z, fx, fz, ground, out);
    }

    /**
     * Whether an oasis's floor is laid over vanilla's holes too (the system property {@code ranges.supports=off} lays it
     * only on rock, as before, and turns off the chunk's supports sweep, mc/Supports: the world as before, for the
     * supports check's comparison).
     */
    public static final boolean SEAL_FLOOR = !"off".equals(System.getProperty("ranges.supports", "").trim());

    private static final Mat LEAVES = Mat.of("minecraft:jungle_leaves[persistent=true]");
    private static final Mat LOG = Mat.of("minecraft:jungle_log");

    private static void oasisColumn(long seed, Oasis o, int x, int z, double fx, double fz, double ground, List<Span> out) {
        Kind k = Kind.DESERT;
        double[] fd = o.floorAt(seed, fx, fz);
        if (fd == null) return;
        double f = fd[0], d = fd[1];
        Mat wall = Mat.SAND_WALL;
        Mat sand = SAND;
        Mat sandstone = SANDSTONE;
        double px = o.pool()[0], pz = o.pool()[1], pr = o.pool()[2], depth = o.pool()[3];
        double sx = o.sky()[0], sz = o.sky()[1], sr = o.sky()[2];
        double dp = Ops.hypot(fx - px, fz - pz) * (1.0 + 0.1 * Ops.perlin(seed ^ 0xDE81L, fx / 5.0, fz / 5.0));
        double ds = Ops.hypot(fx - sx, fz - sz) * (1.0 + 0.15 * Ops.perlin(seed ^ 0xDE82L, fx / 3.0, fz / 3.0));
        double w = o.floor(); // the water's top is at w - 1
        // the skylight: the roof fallen in to the sky, a funnel in the sand about it
        if (ds < sr) {
            add(out, o.floor() + 2.0, ground + OVERCUT, Mode.CUT, AIR, k);
        } else if (ds < sr + 3.0) {
            double t = (ds - sr) / 3.0;
            double top = Math.floor(ground - 2.5 * (1.0 - t));
            add(out, top, ground + OVERCUT, Mode.CUT, AIR, k);
            add(out, top - 1.0, top, Mode.LINE, sand, k);
            add(out, top - 10.0, top - 1.0, Mode.LINE, sandstone, k);
        }
        if (ds >= sr && ds < sr + 1.6) {
            // (the throat's rock: sandstone, so no sand hangs in it)
            add(out, o.floor() + o.h() * 0.5, ground - 3.0, Mode.LINE, wall, k);
        }
        if (d >= 1.0) {
            // the dome's wall
            add(out, f - 3.0, o.floor() + o.h() * 0.7 + 2.0, Mode.LINE, wall, k);
            // (a pool reaching under the wall: its basin)
            if (dp < pr) {
                add(out, w - 1.0 - depth, w, Mode.CUT, AIR, k);
                add(out, w - 1.0 - depth, w, Mode.FILL, WATER, k);
                add(out, w - 3.0 - depth, w - 1.0 - depth, Mode.SEAL, sandstone, k);
                add(out, w - 2.0 - depth, w - 1.0 - depth, Mode.LINE, Mat.POOL_BED, k);
                add(out, w, w + 2.0, Mode.LINE, wall, k);
            } else if (dp < pr + 1.6) {
                add(out, w - 2.0 - depth, w + 1.0, Mode.SEAL, sandstone, k);
                add(out, w - 2.0 - depth, w + 1.0, Mode.LINE, sandstone, k);
            }
            return;
        }
        // the dome
        double roof = o.floor() + o.h() * Math.sqrt(1.0 - d * d) + 1.2 * Ops.perlin(seed ^ 0xDE83L, fx / 7.0, fz / 7.0);
        add(out, f, roof, Mode.CUT, AIR, k);
        add(out, Math.floor(roof), roof + 2.0, Mode.LINE, wall, k);
        add(out, f - 3.0, f - 1.0, Mode.LINE, sandstone, k);
        if (dp < pr) {
            // the pool: still water on a bed of sand, clay and mud, sealed in sandstone
            add(out, w - 1.0 - depth, f, Mode.CUT, AIR, k);
            add(out, w - 1.0 - depth, w, Mode.FILL, WATER, k);
            add(out, w - 3.0 - depth, w - 1.0 - depth, Mode.SEAL, sandstone, k);
            add(out, w - 2.0 - depth, w - 1.0 - depth, Mode.LINE, Mat.POOL_BED, k);
            add(out, w - 4.0 - depth, w - 2.0 - depth, Mode.LINE, sandstone, k);
            if (dp < pr - 1.0 && hash(seed, x, 31, z) < 0.07) add(out, w, w + 1.0, Mode.FILL, Mat.of("minecraft:lily_pad"), k);
            return;
        }
        // the banks: grass by the water, coarse dirt, podzol and moss beyond, then sand; no sand by the water
        double u = hash(seed, x, 32, z);
        String floorBlock;
        if (dp < pr + 4.0) {
            floorBlock = "minecraft:grass_block";
        } else if (dp < pr + 6.5) {
            floorBlock = u < 0.4 ? "minecraft:coarse_dirt" : u < 0.7 ? "minecraft:grass_block" : u < 0.85 ? "minecraft:podzol" : "minecraft:moss_block";
        } else {
            floorBlock = "minecraft:sand";
        }
        add(out, f - 1.0, f, Mode.LINE, Mat.of(floorBlock), k);
        // (Java only: where vanilla's caves or carvers open under the dome's floor, the floor is laid over the hole too,
        // so the lawn's plants stand on it and the pool doesn't drain into the hole; sand left over a hole is set in
        // sandstone by Support. Horizon laid the floor only on rock: James's RC2 floating grass at 2418 54 2040.)
        if (SEAL_FLOOR) add(out, f - 1.0, f, Mode.SEAL, Mat.of(floorBlock), k);
        if (dp < pr + 1.6) {
            add(out, w - 2.0 - depth, w - 1.0, Mode.SEAL, sandstone, k);
            add(out, w - 2.0 - depth, w - 1.0, Mode.LINE, sandstone, k);
        }
        // the palms: trunks of jungle log stepping once toward the water, a crown of fronds
        for (int[] palm : o.palms()) {
            int bx = palm[0], bz = palm[1], height = palm[2], lx = palm[3], lz = palm[4];
            double base = w;
            int knee = height / 2;
            int tx = bx + lx, tz = bz + lz;
            if (x == bx && z == bz) add(out, base, base + (double) knee, Mode.FILL, LOG, k);
            if (x == tx && z == tz) add(out, base + (double) knee, base + (double) height, Mode.FILL, LOG, k);
            int ox = x - tx, oz = z - tz;
            double top = base + (double) height;
            int r2 = ox * ox + oz * oz;
            // (the crown at the top, fronds out along the eight ways, drooping at their tips)
            boolean way = ox == 0 || oz == 0 || Math.abs(ox) == Math.abs(oz);
            if (r2 <= 2) {
                add(out, top, top + 1.0, Mode.FILL, LEAVES, k);
            } else if (way && r2 <= 9) {
                double up = r2 <= 4 ? 1.0 : 0.0;
                add(out, top - 1.0 + up, top + up, Mode.FILL, LEAVES, k);
            } else if (way && (ox == 0 || oz == 0) && r2 == 16) {
                add(out, top - 2.0, top - 1.0, Mode.FILL, LEAVES, k);
            }
        }
        boolean trunk = false;
        for (int[] pa : o.palms()) trunk |= (x == pa[0] && z == pa[1]) || (x == pa[0] + pa[3] && z == pa[1] + pa[4]);
        // the plants on the banks (sugar cane at the water's edge at decoration): grass and ferns on the lawn, azalea
        double v = hash(seed, x, 33, z);
        if (trunk || dp < pr + 1.5) {
            // none
        } else if (floorBlock.equals("minecraft:grass_block")) {
            String plant = v < 0.3 ? "minecraft:short_grass" : v < 0.38 ? "minecraft:fern" : v < 0.41 ? "minecraft:azalea" : v < 0.43 ? "minecraft:flowering_azalea" : null;
            if (plant != null) add(out, f, f + 1.0, Mode.FILL, Mat.of(plant), k);
        }
    }

    private static boolean air(Cell c) {
        return c == Cell.AIR;
    }

    private static final int[][] FOUR = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}};

    /**
     * The desert's decoration in the chunk at x0 z0, on its finished blocks: cacti, dead bushes and bones in the pits
     * and on the dunes; the oasis's spring and sugar cane.
     */
    public static void decorate(World world, int x0, int z0, Look look, List<Placed> plan) {
        Near near = near(world, x0, z0);
        if (!near.any) return;
        long seed = world.seed();
        for (int dz = 0; dz < 16; dz++) {
            for (int dx = 0; dx < 16; dx++) {
                int x = x0 + dx, z = z0 + dz;
                Column c = Caves.column(world, x, z);
                List<Span> spans = new ArrayList<>();
                column(world, near, x, z, c, spans);
                if (spans.isEmpty()) continue;
                // (sand over a hole is set in sandstone by Support, after all the tier's decoration)
                boolean red = false;
                for (Span s : spans) red |= s.mat().equals(Mat.RED_WALL) || s.mat().equals(RED_SAND);
                // the pits' and the dunes' plants and bones: on a sand floor, open over it
                Pit pit = null;
                for (Pit p : near.pits) {
                    if (Ops.hypot((double) x + 0.5 - p.x(), (double) z + 0.5 - p.z()) < p.r() * 0.85) {
                        pit = p;
                        break;
                    }
                }
                boolean dune = false;
                for (Chamber ch : near.chambers) dune |= Ops.hypot((double) x + 0.5 - ch.x(), (double) z + 0.5 - ch.z()) < ch.r() * 0.8;
                boolean oasisSand = false;
                for (Oasis o : near.oases) {
                    double dp = Ops.hypot((double) x + 0.5 - o.pool()[0], (double) z + 0.5 - o.pool()[1]);
                    double d = Ops.hypot((double) x + 0.5 - o.x(), (double) z + 0.5 - o.z());
                    oasisSand |= dp > o.pool()[2] + 8.0 && d < o.r() * 0.85;
                }
                if (pit == null && !dune && !oasisSand) continue;
                int lo = Integer.MAX_VALUE;
                for (Span s : spans) if (s.mode() == Mode.CUT && s.mat().equals(AIR)) lo = Math.min(lo, s.lo());
                if (lo == Integer.MAX_VALUE) continue;
                int floor = Integer.MIN_VALUE;
                for (int y = lo; y < lo + 8; y++) {
                    if (air(look.at(x, y, z)) && !air(look.at(x, y - 1, z))) {
                        floor = y;
                        break;
                    }
                }
                if (floor == Integer.MIN_VALUE) continue;
                double u = hash(seed, x, 41, z);
                // a cactus on a 4-block lattice, at 0 to 2 in its cell (so no two side by side, even across cells),
                // with air on its four sides all the way up
                int cx = Math.floorDiv(x, 4), cz = Math.floorDiv(z, 4);
                boolean lattice = Math.floorMod(x, 4) == (int) (hash(seed, cx, 42, cz) * 3.0) && Math.floorMod(z, 4) == (int) (hash(seed, cx, 43, cz) * 3.0);
                double share = pit != null ? 0.55 : 0.12;
                if (lattice && u < share && !red) {
                    int tall = 1 + (int) (hash(seed, x, 44, z) * 3.0);
                    boolean clear = true;
                    for (int y = floor; y < floor + tall + 1 && clear; y++) {
                        clear = air(look.at(x, y, z));
                        for (int[] o : FOUR) {
                            if (!clear) break;
                            clear = air(look.at(x + o[0], y, z + o[1]));
                        }
                    }
                    if (clear && !air(look.at(x, floor - 2, z))) {
                        plan.add(new Placed(x, floor - 1, z, "minecraft:sand"));
                        for (int y = floor; y < floor + tall; y++) plan.add(new Placed(x, y, z, "minecraft:cactus"));
                        continue;
                    }
                }
                double v = hash(seed, x, 45, z);
                double bones = pit != null ? 0.05 : 0.012;
                if (v < 0.1) {
                    plan.add(new Placed(x, floor, z, "minecraft:dead_bush"));
                } else if (v < 0.1 + bones) {
                    String axis = hash(seed, x, 46, z) < 0.5 ? "minecraft:bone_block[axis=x]" : "minecraft:bone_block[axis=z]";
                    plan.add(new Placed(x, floor, z, axis));
                }
            }
        }
        // the oasis's spring: a notch in the dome's wall 2 to 4 over the pool, falling into it (Springs's fall); sugar
        // cane round the pool where its ground has the water beside it
        for (Oasis o : near.oases) {
            spring(seed, o, x0, z0, look, plan);
            cane(seed, o, x0, z0, look, plan);
        }
    }

    private static void cane(long seed, Oasis o, int x0, int z0, Look look, List<Placed> plan) {
        int w = (int) o.floor();
        double px = o.pool()[0], pz = o.pool()[1], pr = o.pool()[2];
        for (int dz = 0; dz < 16; dz++) {
            for (int dx = 0; dx < 16; dx++) {
                int x = x0 + dx, z = z0 + dz;
                double dp = Ops.hypot((double) x + 0.5 - px, (double) z + 0.5 - pz);
                if (dp < pr - 1.0 || dp > pr + 2.0 || hash(seed, x, 34, z) > 0.6) continue;
                Cell ground = look.at(x, w - 1, z);
                if (ground == Cell.AIR || ground == Cell.WATER || look.at(x, w, z) != Cell.AIR) continue;
                boolean wet = false;
                for (int[] o2 : FOUR) {
                    if (look.at(x + o2[0], w - 1, z + o2[1]) == Cell.WATER) {
                        wet = true;
                        break;
                    }
                }
                if (!wet) continue;
                int tall = 1 + (int) (hash(seed, x, 35, z) * 3.0);
                for (int y = w; y < w + tall; y++) {
                    if (look.at(x, y, z) != Cell.AIR) break;
                    plan.add(new Placed(x, y, z, "minecraft:sugar_cane"));
                }
            }
        }
    }

    private static boolean rock(Cell c) {
        return c == Cell.SOLID || c == Cell.ORE;
    }

    private static void spring(long seed, Oasis o, int x0, int z0, Look look, List<Placed> plan) {
        int w = (int) o.floor();
        int lip = w + 2 + (int) (hash(seed, (int) o.x(), 51, (int) o.z()) * 2.0);
        double px = o.pool()[0], pz = o.pool()[1], pr = o.pool()[2];
        // the pool's columns in this chunk, by the wall (rock beside them from the water's top up past the lip)
        for (int dz = 1; dz < 15; dz++) {
            for (int dx = 1; dx < 15; dx++) {
                int x = x0 + dx, z = z0 + dz;
                if (Ops.hypot((double) x + 0.5 - px, (double) z + 0.5 - pz) >= pr - 0.5 || look.at(x, w - 1, z) != Cell.WATER) continue;
                boolean open = true;
                for (int y = w; y <= lip + 1 && open; y++) open = look.at(x, y, z) == Cell.AIR;
                if (!open) continue;
                for (int[] dir : FOUR) {
                    int wx = x + dir[0], wz = z + dir[1];
                    int sx = dir[1], sz = dir[0];
                    boolean wall = true;
                    for (int y = w; y <= lip + 1 && wall; y++) wall = rock(look.at(wx, y, wz));
                    if (wall && rock(look.at(wx + dir[0], lip, wz + dir[1])) && rock(look.at(wx + sx, lip, wz + sz)) && rock(look.at(wx - sx, lip, wz - sz))) {
                        for (int y = w; y < lip; y++) plan.add(new Placed(x, y, z, "minecraft:water[level=8]"));
                        plan.add(new Placed(x, lip, z, "minecraft:water[level=1]"));
                        plan.add(new Placed(wx, lip, wz, "minecraft:water"));
                        return;
                    }
                }
            }
        }
    }

    private static final class BandsNear {
        long seed;
        int i = Integer.MIN_VALUE, j;
        Near near;
    }

    private static final ThreadLocal<BandsNear> BANDS = ThreadLocal.withInitial(BandsNear::new);

    /**
     * The desert's cave biomes' bands under a column: {oasis, desert}, each {lo, hi} or null. The oasis's (its dome,
     * floor less 3 to its roof and 3 over) and the desert caves' (the province's cave level: its galleries' and
     * chambers' floors less 4 up to 14 over).
     */
    public static int[][] bands(World world, int x, int z, Column c) {
        BandsNear b = BANDS.get();
        long seed = world.seed();
        if (b.near == null || b.seed != seed || b.i != (x >> 4) || b.j != (z >> 4)) {
            b.near = near(world, x & ~15, z & ~15);
            b.seed = seed;
            b.i = x >> 4;
            b.j = z >> 4;
        }
        Near near = b.near;
        if (!near.any) return new int[2][];
        double fx = (double) x + 0.5, fz = (double) z + 0.5;
        int[] oasis = null;
        for (Oasis o : near.oases) {
            double[] fd = o.floorAt(seed, fx, fz);
            if (fd == null) continue;
            if (fd[1] < 1.05) {
                oasis = new int[] {(int) Math.floor(o.floor() - 1.0 - o.pool()[3] - 3.0), (int) (fd[0] + o.h() + 3.0)};
                break;
            }
        }
        int[] desert = null;
        if (province(world, x, z, c) > 0.5) {
            double l = level(world, x, z);
            desert = new int[] {(int) (l - 7.0), (int) (l + 14.0)};
        }
        return new int[][] {oasis, desert};
    }

    /** The desert caves' volumes within r of x z: the dune chambers and the oases. */
    public static void sitesNear(World world, int x, int z, int r, List<Site> out) {
        int i0 = Math.floorDiv(x - r, CHAMBER_CELL), i1 = Math.floorDiv(x + r, CHAMBER_CELL);
        int j0 = Math.floorDiv(z - r, CHAMBER_CELL), j1 = Math.floorDiv(z + r, CHAMBER_CELL);
        for (int j = j0; j <= j1; j++) {
            for (int i = i0; i <= i1; i++) {
                Chamber ch = chamberIn(world, i, j);
                if (ch != null) {
                    out.add(new Site(Kind.DESERT, (int) (ch.x() - ch.r()), (int) ch.floor(), (int) (ch.z() - ch.r()),
                            (int) (ch.x() + ch.r()), (int) (ch.floor() + ch.h()) + 1, (int) (ch.z() + ch.r())));
                }
            }
        }
        for (Oasis o : oasesNear(world, x, z, r)) {
            out.add(new Site(Kind.DESERT, (int) (o.x() - o.r()), (int) (o.floor() - 1.0 - o.pool()[3]), (int) (o.z() - o.r()),
                    (int) (o.x() + o.r()), (int) (o.floor() + o.h()) + 1, (int) (o.z() + o.r())));
        }
    }

    /** The oases within r of x z. */
    public static List<Oasis> oasesNear(World world, int x, int z, int r) {
        int i0 = Math.floorDiv(x - r, OASIS_CELL), i1 = Math.floorDiv(x + r, OASIS_CELL);
        int j0 = Math.floorDiv(z - r, OASIS_CELL), j1 = Math.floorDiv(z + r, OASIS_CELL);
        List<Oasis> out = new ArrayList<>();
        for (int j = j0; j <= j1; j++) {
            for (int i = i0; i <= i1; i++) {
                Oasis o = oasisIn(world, i, j);
                if (o != null && Ops.hypot(o.x() - (double) x, o.z() - (double) z) <= (double) r + o.r()) out.add(o);
            }
        }
        return out;
    }

    /** The pits within r of x z. */
    public static List<Pit> pitsNear(World world, int x, int z, int r) {
        int i0 = Math.floorDiv(x - r, PIT_CELL), i1 = Math.floorDiv(x + r, PIT_CELL);
        int j0 = Math.floorDiv(z - r, PIT_CELL), j1 = Math.floorDiv(z + r, PIT_CELL);
        List<Pit> out = new ArrayList<>();
        for (int j = j0; j <= j1; j++) {
            for (int i = i0; i <= i1; i++) {
                Pit p = pitIn(world, i, j);
                if (p != null && Ops.hypot(p.x() - (double) x, p.z() - (double) z) <= (double) r) out.add(p);
            }
        }
        return out;
    }

    /** The skylights and pits within r of x z (openings), and the oases' pools (lakes), for Wilds. */
    public static void sense(World world, int x, int z, int r, Sense sense) {
        for (Oasis o : oasesNear(world, x, z, r)) {
            float g = Caves.column(world, (int) o.sky()[0], (int) o.sky()[1]).ground;
            sense.openings.add(new Caves.Opening((float) o.sky()[0], g, (float) o.sky()[1], (float) o.sky()[2], 0.0f, 1.0f, 0.0f));
            sense.lakes.add(new Caves.Lake((float) o.pool()[0], (float) o.floor(), (float) o.pool()[1], (float) o.pool()[2]));
        }
        for (Pit p : pitsNear(world, x, z, r)) {
            sense.openings.add(new Caves.Opening((float) p.x(), (float) (p.ground() - p.depth()), (float) p.z(), (float) p.r(), 0.0f, 1.0f, 0.0f));
        }
    }
}
