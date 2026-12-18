package horizons.ranges.map;

import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Optional;
import java.util.function.Supplier;

/**
 * Port of continents/geothermal.rs. Geothermal areas (docs/features-geothermal.md): rare, large patches of hot ground,
 * each put together from a kit of sub-features so no two look alike, built in vanilla blocks by a decoration feature
 * (ranges:ground/geothermal; terrain.rs {@code geothermal_plan}). By the climate:
 * <ul>
 *   <li>Yellowstone (temperate and warm): white sinter ground; 1 to 4 geysers, and some of: a prismatic spring with
 *       its runoff fanning down the slope, travertine terraces, magma-floored hot springs, mud pots, a fumarole field
 *       of steam vents on sulfur-yellow ground, hot pools;
 *   <li>Iceland (frozen and cold): a lava field of basalt lifting and falling, its edge broken into outcrops, moss and
 *       gravel, dead snags about it; 1 to 3 geysers, and some of: moss blankets, black-sand flats, hot springs, a steam
 *       field, lava fissures, hot pools;
 *   <li>Dead Sea (arid): a white salt flat, and some of: a salt lake with crust shelves, salt pillars, a dark mud
 *       shore, cracked polygon crust, brine pools.
 * </ul>
 * Lone magma-floored hot springs lie between the areas in the temperate and cold country.
 *
 * <p>A geyser is the game's own: potent sulfur with water over it and magma (erupting now and then) or lava (all the
 * time) under it. Vanilla's own surface lava is gone from a Ranges world: these fissures (and the ruined portals') are
 * the only lava under the sky.
 *
 * <p>Sites are kept in a per-thread cache (as Rust's thread_local), so a {@link Site} handed out is shared: never
 * change it.
 */
public final class Geothermal {
    private Geothermal() {}

    /** One site a cell of this many blocks, at most, kept a margin in from its edges. */
    public static final int CELL = 2048;
    static final int MARGIN = 280;
    /** The share of cells that try for a site (the land must suit it too). */
    static final double KEEP = 0.85;
    /** One lone hot spring a cell of this many blocks, at most. */
    public static final int LONE_CELL = 640;
    static final double LONE_KEEP = 0.3;

    /**
     * A patch's kind (Rust's {@code enum Kind}). A class rather than a Java enum so that {@link #name()} answers as
     * Rust's {@code Kind::name} does ("iceland", "yellowstone", "dead sea").
     */
    public static final class Kind {
        public static final Kind ICELAND = new Kind("iceland", 0);
        public static final Kind YELLOWSTONE = new Kind("yellowstone", 1);
        public static final Kind DEAD_SEA = new Kind("dead sea", 2);
        private final String name;
        private final int ordinal;

        private Kind(String name, int ordinal) {
            this.name = name;
            this.ordinal = ordinal;
        }

        /** Rust's {@code Kind::name}: "iceland", "yellowstone" or "dead sea". */
        public String name() {
            return name;
        }

        /** The variant's place in Rust's declaration (Iceland 0, Yellowstone 1, DeadSea 2). */
        public int ordinal() {
            return ordinal;
        }

        @Override
        public String toString() {
            return name;
        }
    }

    /** What a pool is, for its depth and colours. */
    public enum Form {
        /** A hot pool (bubbling over magma in its middle if hot) or a brine pool. */
        PLAIN,
        /** Yellowstone's big spring: deep blue in the middle, a shallow light shelf about it, coloured runoff beyond. */
        PRISMATIC,
        /** A travertine terrace's lobe: a block of water on calcite; a shelf's lobes run together. */
        TERRACE,
        /** A geyser: a basin on a sinter cone, the vent in its middle (lava or magma, potent sulfur, water). */
        GEYSER,
        /** A hot spring floored with magma: bubble columns all through it. */
        MAGMA,
        /** A mud pot: mud, and a bubbling eye in its middle. */
        MUD_POT,
        /** The Dead Sea's salt lake. */
        LAKE
    }

    /**
     * A pool: its middle, radius, depth and water level (absolute y of its top water block). {@code hot}: magma under
     * its middle and bubbling water over it. Pools of a {@code group} at the same level may run together (a terrace
     * shelf's lobes). {@code continuous}: a geyser with lava under it. Its long way {@code axisX, axisZ} (a unit vector)
     * and how many times longer than wide it is ({@code stretch}, 1 round); {@code r} is its half-length.
     */
    public record Pool(double x, double z, double r, int depth, int level, boolean hot, Form form, int group,
            boolean continuous, double axisX, double axisZ, double stretch) {
        Pool withGroup(int g) {
            return new Pool(x, z, r, depth, level, hot, form, g, continuous, axisX, axisZ, stretch);
        }
    }

    /** A stretch of ground of its own in a patch. */
    public enum Zone {
        /** Steam vents on sulfur-yellow ground (Iceland: tuff and sulfur). */
        FUMAROLES,
        /** Moss over the lava field. */
        MOSS,
        /** Black sand (black concrete powder and gravel). */
        BLACK_SAND,
        /** Salt crust cracked into polygons, the cracks raised ridges. */
        CRUST
    }

    /** Iceland's fissure: from (ax az) to (bx bz), the lava's level. */
    public record Fissure(double ax, double az, double bx, double bz, int level) {}

    /** A zone's middle, radius and kind. */
    public record ZoneAt(double x, double z, double r, Zone zone) {}

    /** A runoff channel from a geyser down the slope: from (ax az) to (bx bz). */
    public record Channel(double ax, double az, double bx, double bz) {}

    /** A salt pillar: middle, radius, height over the ground (or the lake's water). */
    public record Pillar(double x, double z, double r, int h) {}

    /** A dead snag: where, height, log. */
    public record Snag(double x, double z, int h, String log) {}

    /** A sub-feature's footprint: middle and radius. */
    public record Spot(double x, double z, double r) {}

    /** One site (Rust's {@code Site}). Shared from the cache once built: never change it. */
    public static final class Site {
        public double x, z, r;
        public Kind kind;
        /** The map's ground at the middle. */
        public double ground;
        /** A lone hot spring between the areas. */
        public boolean lone;
        public List<Pool> pools = new ArrayList<>();
        public List<Fissure> fissures = new ArrayList<>();
        /** Steam vents (a lit signal campfire buried under the ground's top block): {x, z} each. */
        public List<double[]> steam = new ArrayList<>();
        /** The way the ground falls at the prismatic spring (x, z), and how strongly (0.3 to 1). */
        public double[] fan = {1.0, 0.0, 0.3};
        public List<ZoneAt> zones = new ArrayList<>();
        public List<Channel> channels = new ArrayList<>();
        public List<Pillar> pillars = new ArrayList<>();
        public List<Snag> snags = new ArrayList<>();
        /** A dark mud shore about the salt lake. */
        public boolean mudShore;
        /** The Dead Sea's patch drawn out along its lake (its long way, and how much: 1 round). */
        public double axisX = 1.0, axisZ = 0.0, stretch = 1.0;
        /** The sub-features' footprints: Yellowstone's sinter spreads from them. */
        public List<Spot> spots = new ArrayList<>();
        /** The sub-features it was built from, for the measures. */
        public List<String> kit = new ArrayList<>();

        Site(double x, double z, double r, Kind kind, double ground, boolean lone) {
            this.x = x;
            this.z = z;
            this.r = r;
            this.kind = kind;
            this.ground = ground;
            this.lone = lone;
        }

        void freeze() {
            pools = Collections.unmodifiableList(pools);
            fissures = Collections.unmodifiableList(fissures);
            steam = Collections.unmodifiableList(steam);
            zones = Collections.unmodifiableList(zones);
            channels = Collections.unmodifiableList(channels);
            pillars = Collections.unmodifiableList(pillars);
            snags = Collections.unmodifiableList(snags);
            spots = Collections.unmodifiableList(spots);
            kit = Collections.unmodifiableList(kit);
        }
    }

    static double unit(long seed, long a, long b, long salt) {
        return (double) (Ops.mix4(seed ^ 0x6E07_4E2AL, a, b, salt) >>> 11) / (double) (1L << 53);
    }

    static double dist(double ax, double az, double bx, double bz) {
        return Ops.hypot(ax - bx, az - bz);
    }

    /**
     * Whether pool p keeps clear of the others: 3.2 blocks between their edges (room for both rims), 0.8 between a
     * cascade's terraces, 6 by the lake, unless they are a group's at one level.
     */
    static boolean clear(List<Pool> pools, Pool p) {
        for (Pool q : pools) {
            double gap = q.form == Form.LAKE || p.form == Form.LAKE ? 6.0
                    : q.form == Form.TERRACE && p.form == Form.TERRACE ? 0.8 : 3.2;
            double dx = p.x - q.x, dz = p.z - q.z;
            boolean ok = (q.group == p.group && q.level == p.level)
                    || Ops.hypot(dx, dz) > reachToward(q, dx, dz) + reachToward(p, -dx, -dz) + gap;
            if (!ok) return false;
        }
        return true;
    }

    /** How far a pool reaches from its middle the way (dx, dz): its radius; a drawn-out lake's, its wobble and all. */
    static double reachToward(Pool p, double dx, double dz) {
        if (p.stretch == 1.0) return p.r;
        double u = dx * p.axisX + dz * p.axisZ, v = dz * p.axisX - dx * p.axisZ;
        double q = Ops.hypot(u / p.r, v * p.stretch / p.r);
        double d = Ops.hypot(dx, dz);
        return 1.25 * (q > 1e-9 ? d / q : p.r / p.stretch);
    }

    /** How many spots a cell tries for its site. */
    static final long TRIES = 20;
    /** A geyser's sinter cone: how far out from its basin it reaches (blocks), and how high over the ground at most. */
    static final double CONE_REACH = 6.0;
    static final int CONE_OVER = 3;
    /** A Yellowstone or Iceland patch's radius (blocks), least and most. */
    static final double SMALL0 = 24.0, SMALL1 = 40.0;

    private static final double TAU = 2.0 * Math.PI;

    // ---- the columns the sites are read from -----------------------------------------------------------------------

    /** Where the sites read their columns: the world's, or (for the parity checks only) a table of Rust's. */
    @FunctionalInterface
    public interface Columns {
        Column at(int x, int z);
    }

    private static final ThreadLocal<Columns> SOURCE = new ThreadLocal<>();

    /**
     * For the headless parity checks only: {@code f} on this thread with the sites reading their columns from
     * {@code columns} instead of the world's, on a site cache of its own (cleared before and after).
     */
    public static <T> T withColumns(Columns columns, Supplier<T> f) {
        Columns before = SOURCE.get();
        Cache saved = CACHE.get();
        SOURCE.set(columns);
        CACHE.set(new Cache());
        try {
            return f.get();
        } finally {
            SOURCE.set(before);
            CACHE.set(saved);
        }
    }

    /**
     * The map's column (Rust's {@code world.column}, read without the peaks), through the column caches: the same
     * values, shared (never change it).
     */
    static Column col(World world, int x, int z) {
        Columns src = SOURCE.get();
        return src != null ? src.at(x, z) : world.cachedColumn(x, z);
    }

    /**
     * Whether a patch of radius r suits the land about x z: dry land off the sea, the middle off the streams and
     * fairly level, and no ground about it far over or under the middle's.
     */
    static boolean suits(World world, double x, double z, double r, boolean wet) {
        Column c = col(world, (int) x, (int) z);
        double g = c.ground;
        if (c.water > Column.DRY || !(g >= 66.0 && g < 200.0) || c.slope > 0.25f || (double) c.toWater < 16.0
                || (double) c.toSea < r + 30.0)
            return false;
        double[] fs = {0.2, 0.4, 0.55, 0.7, 0.85, 0.95};
        for (int k = 0; k < 24; k++) {
            double ang = (double) k * TAU / 24.0;
            for (double f : fs) {
                Column q = col(world, (int) (x + r * f * Math.cos(ang)), (int) (z + r * f * Math.sin(ang)));
                boolean ok = (double) q.toSea > 8.0
                        && (wet || (q.water <= Column.DRY && (double) q.toWater > 4.0))
                        && q.slope < 0.6f
                        && Math.abs((double) q.ground - g) < 0.12 * r * f + 6.0;
                if (!ok) return false;
            }
        }
        return true;
    }

    // ---- the site cache (per thread, as Rust's thread_local SITES) --------------------------------------------------

    private static final class Cache {
        long seed;
        boolean seeded;
        final HashMap<Long, Optional<Site>> sites = new HashMap<>(), lones = new HashMap<>();
    }

    private static final ThreadLocal<Cache> CACHE = ThreadLocal.withInitial(Cache::new);

    private static Site cached(World world, int cx, int cz, boolean lone, Supplier<Site> make) {
        Cache cache = CACHE.get();
        long key = ((long) cx << 32) | (cz & 0xffffffffL);
        HashMap<Long, Optional<Site>> m = lone ? cache.lones : cache.sites;
        if (cache.seeded && cache.seed == world.seed()) {
            Optional<Site> hit = m.get(key);
            if (hit != null) return hit.orElse(null);
        }
        long missed = World.misses();
        // (from the land without the peaks, which keep clear of the sites: peaks.rs)
        Site s = Peaks.without(make);
        if (s != null) s.freeze();
        // (a site read past an unbuilt tile, on the pack's reader, isn't the map's: not kept)
        if (World.misses() != missed) return s;
        if (!cache.seeded || cache.seed != world.seed() || cache.sites.size() + cache.lones.size() > 8192) {
            cache.seed = world.seed();
            cache.seeded = true;
            cache.sites.clear();
            cache.lones.clear();
        }
        m.put(key, Optional.ofNullable(s));
        return s;
    }

    /** The site of cell (cx, cz), or null if it has none. */
    public static Site site(World world, int cx, int cz) {
        return cached(world, cx, cz, false, () -> siteInner(world, cx, cz));
    }

    /** The lone hot spring of lone cell (cx, cz), or null if it has none. */
    public static Site lone(World world, int cx, int cz) {
        return cached(world, cx, cz, true, () -> loneInner(world, cx, cz));
    }

    static Kind kindOf(Column c) {
        if (Ecology.arid(c)) return Kind.DEAD_SEA;
        if (Ecology.klass(c) <= 1) return Kind.ICELAND;
        return Kind.YELLOWSTONE;
    }

    static Site loneInner(World world, int cx, int cz) {
        long seed = world.seed();
        long a = cx, b = cz;
        if (unit(seed, a, b, 90_001) >= LONE_KEEP) return null;
        double span = LONE_CELL - 200;
        double x = (double) (cx * LONE_CELL + 100) + span * unit(seed, a, b, 90_002);
        double z = (double) (cz * LONE_CELL + 100) + span * unit(seed, a, b, 90_003);
        Column c = col(world, (int) x, (int) z);
        double g = c.ground;
        if (c.water > Column.DRY || c.slope > 0.3f || (double) c.toWater < 10.0 || (double) c.toSea < 40.0
                || !(g >= 64.0 && g < 220.0))
            return null;
        Kind kind = kindOf(c);
        if (kind == Kind.DEAD_SEA) return null;
        for (int k = 0; k < 8; k++) {
            double ang = (double) k * TAU / 8.0;
            double level = col(world, (int) (x + 7.0 * Math.cos(ang)), (int) (z + 7.0 * Math.sin(ang))).ground;
            if (Math.abs(level - g) > 2.5) return null;
        }
        // (away from the big areas)
        int bx = Math.floorDiv((int) x, CELL), bz = Math.floorDiv((int) z, CELL);
        for (int dz = -1; dz <= 1; dz++)
            for (int dx = -1; dx <= 1; dx++) {
                Site s = site(world, bx + dx, bz + dz);
                if (s != null && Ops.hypot(s.x - x, s.z - z) < s.r * 1.4 + 60.0) return null;
            }
        Site s = new Site(x, z, 11.0, kind, g, true);
        double pr = 2.0 + 1.5 * unit(seed, a, b, 90_004);
        int depth = 1 + (int) (unit(seed, a, b, 90_005) * 2.0);
        s.pools.add(new Pool(x, z, pr, depth, (int) Math.floor(c.ground) - 1, true, Form.MAGMA, 0, false, 1.0, 0.0, 1.0));
        s.kit.add("lone hot spring");
        return s;
    }

    static Site siteInner(World world, int cx, int cz) {
        long seed = world.seed();
        long a = cx, b = cz;
        if (unit(seed, a, b, 1) >= KEEP) return null;
        double span = CELL - 2 * MARGIN;
        double u4 = unit(seed, a, b, 4);
        // (up to TRIES spots in the cell, the first that suits; a Dead Sea's only where its lake fits, in a basin)
        for (long t = 0; t < TRIES; t++) {
            double x = (double) (cx * CELL + MARGIN) + span * unit(seed, a, b, 2 + 16 * t);
            double z = (double) (cz * CELL + MARGIN) + span * unit(seed, a, b, 3 + 16 * t);
            Column c = col(world, (int) x, (int) z);
            Kind kind = kindOf(c);
            double r = kind == Kind.DEAD_SEA ? 120.0 + 80.0 * u4 : SMALL0 + (SMALL1 - SMALL0) * u4;
            if (suits(world, x, z, r, kind == Kind.DEAD_SEA)) {
                // (a basin for a Dead Sea's lake, first sampled cheaply: the lake covers the ring at 0.3 of the
                // radius, and needs the ground under it within 24 blocks)
                if (kind == Kind.DEAD_SEA) {
                    double lo = Double.MAX_VALUE, hi = -Double.MAX_VALUE;
                    for (int k = 0; k < 12; k++) {
                        double ang = (double) k * TAU / 12.0;
                        double g = col(world, (int) (x + r * 0.3 * Math.cos(ang)), (int) (z + r * 0.3 * Math.sin(ang))).ground;
                        lo = Ops.min(lo, g);
                        hi = Ops.max(hi, g);
                    }
                    if (hi - lo > 24.0) continue;
                }
                Site s = new Site(x, z, r, kind, c.ground, false);
                new Builder(world, s, a, b).build();
                if (s.kind == Kind.DEAD_SEA && s.pools.stream().noneMatch(p -> p.form == Form.LAKE)) continue;
                return s;
            }
        }
        return null;
    }

    private static Pool pool(double x, double z, double r, int depth, int level, boolean hot, Form form) {
        return new Pool(x, z, r, depth, level, hot, form, 0, false, 1.0, 0.0, 1.0);
    }

    private static final List<String> YELLOWSTONE_MUST = List.of("terraces", "geysers");
    private static final List<String> YELLOWSTONE_OPTIONS =
            List.of("prismatic spring", "hot springs", "mud pots", "fumaroles", "hot pools");
    private static final List<String> ICELAND_MUST = List.of("lava field", "geysers");
    private static final List<String> ICELAND_OPTIONS =
            List.of("moss blankets", "black sand", "hot springs", "steam field", "fissures", "hot pools");
    private static final List<String> DEAD_SEA_MUST =
            List.of("salt flat", "salt lake", "polygon crust", "salt pillars", "mud shore");
    private static final List<String> DEAD_SEA_OPTIONS = List.of("brine pools");

    /**
     * Puts a site's sub-features together (Rust's {@code build}): what every patch of its kind has, then others from
     * its kit in an order of the site's own until it has 3 to 6 (each only where it fits).
     */
    private static final class Builder {
        final World world;
        final Site s;
        final long seed, a, b;
        final double x, z, r;
        final List<Spot> spots = new ArrayList<>();
        long salt = 10_000L;
        final List<Pool> pools = new ArrayList<>();
        int group = 0;

        Builder(World world, Site s, long a, long b) {
            this.world = world;
            this.s = s;
            this.seed = world.seed();
            this.a = a;
            this.b = b;
            this.x = s.x;
            this.z = s.z;
            this.r = s.r;
        }

        double u(long salt) {
            return unit(seed, a, b, salt);
        }

        int levelAt(double px, double pz) {
            return (int) Math.floor(col(world, (int) px, (int) pz).ground) - 1;
        }

        double h(double px, double pz, double dx, double dz) {
            return col(world, (int) (px + dx), (int) (pz + dz)).ground;
        }

        /** The way the ground falls about a point (over 16 blocks) and by how much: {dirX, dirZ, len}. */
        double[] grad(double px, double pz) {
            double gx = h(px, pz, 8.0, 0.0) - h(px, pz, -8.0, 0.0);
            double gz = h(px, pz, 0.0, 8.0) - h(px, pz, 0.0, -8.0);
            double len = Ops.hypot(gx, gz);
            if (len < 0.3) {
                double a0 = TAU * unit(seed, a, b, 8 + (((long) px) & 63));
                return new double[] {Math.cos(a0), Math.sin(a0), len};
            }
            return new double[] {-gx / len, -gz / len, len};
        }

        boolean inside(double px, double pz, double pr) {
            return dist(px, pz, x, z) + pr < r * 0.75;
        }

        /** Dry ground, off the map's streams and ponds. */
        boolean dry(double px, double pz, double pr) {
            Column c = col(world, (int) px, (int) pz);
            return c.water <= Column.DRY && (double) c.toWater >= pr + 6.0;
        }

        /** A spot for a sub-feature of footprint fr, clear of the others' footprints; null if none. */
        double[] spot(double fr) {
            for (int i = 0; i < 40; i++) {
                salt += 3;
                double ang = TAU * u(salt);
                double d = r * 0.68 * Math.sqrt(u(salt + 1));
                double px = x + d * Math.cos(ang), pz = z + d * Math.sin(ang);
                if (!inside(px, pz, fr * 0.5)) continue;
                boolean apart = true;
                for (Spot q : spots)
                    if (!(dist(px, pz, q.x(), q.z()) > fr + q.r())) {
                        apart = false;
                        break;
                    }
                if (apart && dry(px, pz, fr * 0.3)) {
                    spots.add(new Spot(px, pz, fr));
                    return new double[] {px, pz};
                }
            }
            return null;
        }

        boolean add(Pool p) {
            p = p.withGroup(group);
            if (inside(p.x, p.z, p.r) && dry(p.x, p.z, p.r) && clear(pools, p)) {
                pools.add(p);
                group += 1;
                return true;
            }
            return false;
        }

        /** A point for a stretch of ground. */
        double[] zoneAt(long salt) {
            double ang = TAU * u(salt);
            double d = r * 0.6 * Math.sqrt(u(salt + 1));
            return new double[] {x + d * Math.cos(ang), z + d * Math.sin(ang)};
        }

        Pool first(Form form) {
            for (Pool p : pools) if (p.form == form) return p;
            return null;
        }

        /** The lake's level if it fits at c along axis, stretched, half-length la; else null (Rust's `fits`). */
        Integer fits(Site geo, double cx, double cz, double axX, double axZ, double stretch, double la) {
            double lo = Double.MAX_VALUE, hi = -Double.MAX_VALUE;
            int n = (int) Math.ceil(1.15 * la / 12.0);
            for (int i = -n; i <= n; i++)
                for (int j = -n; j <= n; j++) {
                    double u0 = (double) i * 12.0, v0 = (double) j * 12.0 / stretch;
                    double q = Ops.hypot(u0 / la, v0 * stretch / la);
                    if (q > 1.15) continue;
                    double px = cx + u0 * axX - v0 * axZ, pz = cz + u0 * axZ + v0 * axX;
                    Column c = col(world, (int) px, (int) pz);
                    if (c.water > Column.DRY || c.toWater < 4.0f || reach(seed, geo, px, pz) > 0.93) return null;
                    if (q <= 1.0) {
                        lo = Ops.min(lo, c.ground);
                        hi = Ops.max(hi, c.ground);
                        if (hi - lo > 24.0) return null;
                    }
                }
            return hi - lo <= 24.0 ? (int) Math.floor(lo) - 1 : null;
        }

        void build() {
            if (s.kind == Kind.DEAD_SEA) {
                // drawn out along its lake
                double ang = Math.PI * u(57);
                s.axisX = Math.cos(ang);
                s.axisZ = Math.sin(ang);
                s.stretch = 1.25;
            }
            double shapeX = s.axisX, shapeZ = s.axisZ, shapeStretch = s.stretch;
            List<String> must, options;
            if (s.kind == Kind.YELLOWSTONE) {
                must = YELLOWSTONE_MUST;
                options = YELLOWSTONE_OPTIONS;
            } else if (s.kind == Kind.ICELAND) {
                must = ICELAND_MUST;
                options = ICELAND_OPTIONS;
            } else {
                must = DEAD_SEA_MUST;
                options = DEAD_SEA_OPTIONS;
            }
            List<String> rest = new ArrayList<>(options);
            for (int i = rest.size() - 1; i >= 1; i--) {
                int j = (int) (u(50 + i) * (double) (i + 1));
                Collections.swap(rest, i, j);
            }
            // (the ones picked, the big things first while there is room; the rest after them)
            int want = 3 + (int) (u(49) * 4.0);
            int picked = Math.min(Math.max(want - must.size(), 0), rest.size());
            List<String> chosen = new ArrayList<>(rest.subList(0, picked));
            chosen.sort((p, q) -> Integer.compare(bigFirst(p), bigFirst(q)));
            List<String> queue = new ArrayList<>(must);
            queue.addAll(chosen);
            queue.addAll(rest.subList(picked, rest.size()));
            List<String> kit = new ArrayList<>();
            for (String name : queue) {
                if (kit.size() >= want && !must.contains(name)) break;
                if (kit.contains(name)) continue;
                boolean placed = switch (name) {
                    case "salt flat", "lava field" -> true;
                    case "salt lake", "mud shore" -> saltLake(name, kit, shapeX, shapeZ, shapeStretch);
                    case "prismatic spring", "terraces" -> prismatic(name, kit);
                    case "geysers" -> geysers();
                    case "hot springs" -> {
                        int made = 0;
                        for (long k = 0; k < 2 + (long) (u(31) * 3.0); k++) {
                            double[] p = spot(9.0);
                            if (p == null) break;
                            double hr = 2.0 + 2.5 * Math.pow(u(4000 + k), 1.3);
                            made += add(pool(p[0], p[1], hr, 1 + (int) (u(4100 + k) * 2.0), levelAt(p[0], p[1]), true,
                                    Form.MAGMA)) ? 1 : 0;
                        }
                        yield made > 0;
                    }
                    case "mud pots" -> {
                        int made = 0;
                        double[] p = spot(12.0);
                        if (p != null) {
                            for (long k = 0; k < 4 + (long) (u(32) * 4.0); k++) {
                                double ang = TAU * u(5000 + k);
                                double d = 8.0 * Math.sqrt(u(5100 + k));
                                double qx = p[0] + d * Math.cos(ang), qz = p[1] + d * Math.sin(ang);
                                made += add(pool(qx, qz, 1.3 + 1.0 * u(5200 + k), 1, levelAt(qx, qz), true,
                                        Form.MUD_POT)) ? 1 : 0;
                            }
                        }
                        yield made > 0;
                    }
                    case "fumaroles", "steam field" -> {
                        int before = s.steam.size();
                        double[] p = spot(18.0);
                        if (p != null) {
                            double fr = 10.0 + 7.0 * u(33);
                            s.zones.add(new ZoneAt(p[0], p[1], fr, Zone.FUMAROLES));
                            for (long k = 0; k < 3 + (long) (u(34) * 4.0); k++) {
                                double ang = TAU * u(6000 + k);
                                double d = fr * 0.75 * Math.sqrt(u(6100 + k));
                                double vx = p[0] + d * Math.cos(ang), vz = p[1] + d * Math.sin(ang);
                                boolean ok = true;
                                for (double[] w : s.steam)
                                    if (!(dist(w[0], w[1], vx, vz) > 3.0)) {
                                        ok = false;
                                        break;
                                    }
                                if (ok)
                                    for (Pool q : pools)
                                        if (!(dist(q.x, q.z, vx, vz) > q.r + 4.0)) {
                                            ok = false;
                                            break;
                                        }
                                if (ok) s.steam.add(new double[] {vx, vz});
                            }
                        }
                        yield s.steam.size() > before;
                    }
                    case "hot pools", "brine pools" -> {
                        boolean brine = s.kind == Kind.DEAD_SEA;
                        int made = 0;
                        for (long k = 0; k < 2 + (long) (u(35) * 3.0); k++) {
                            double[] p = spot(8.0);
                            if (p == null) break;
                            double hr = 1.5 + 3.0 * Math.pow(u(7000 + k), 1.5);
                            int depth = brine ? 0 : 1 + (int) (u(7100 + k) * 2.0);
                            made += add(pool(p[0], p[1], hr, depth, levelAt(p[0], p[1]), !brine && u(7200 + k) < 0.5,
                                    Form.PLAIN)) ? 1 : 0;
                        }
                        yield made > 0;
                    }
                    case "moss blankets" -> {
                        for (long k = 0; k < 1 + (long) (u(36) * 3.0); k++) {
                            double[] p = zoneAt(8000 + 2 * k);
                            s.zones.add(new ZoneAt(p[0], p[1], 20.0 + 25.0 * u(8100 + k), Zone.MOSS));
                        }
                        yield true;
                    }
                    case "black sand" -> {
                        for (long k = 0; k < 1 + (long) (u(37) * 2.0); k++) {
                            double[] p = zoneAt(8200 + 2 * k);
                            s.zones.add(new ZoneAt(p[0], p[1], 15.0 + 25.0 * u(8300 + k), Zone.BLACK_SAND));
                        }
                        yield true;
                    }
                    case "polygon crust" -> {
                        for (long k = 0; k < 2 + (long) (u(38) * 4.0); k++) {
                            double[] p = zoneAt(8400 + 2 * k);
                            s.zones.add(new ZoneAt(p[0], p[1], 25.0 + 35.0 * u(8500 + k), Zone.CRUST));
                        }
                        yield true;
                    }
                    case "salt pillars" -> pillars();
                    case "fissures" -> fissures();
                    default -> false;
                };
                if (placed && !kit.contains(name)) kit.add(name);
            }
            if (s.kind == Kind.ICELAND) {
                // dead snags about the edge (stripped logs, no leaves)
                for (long k = 0; k < 4 + (long) (u(41) * 7.0); k++) {
                    double ang = TAU * u(9500 + k);
                    double d = r * (0.8 + 0.12 * u(9600 + k));
                    double px = x + d * Math.cos(ang), pz = z + d * Math.sin(ang);
                    String log = u(9700 + k) < 0.7 ? "minecraft:stripped_spruce_log[axis=y]"
                            : "minecraft:stripped_birch_log[axis=y]";
                    if (dry(px, pz, 1.0)) s.snags.add(new Snag(px, pz, 3 + (int) (u(9800 + k) * 4.0), log));
                }
            }
            s.pools = pools;
            s.kit = kit;
            s.spots = spots;
        }

        static int bigFirst(String k) {
            return switch (k) {
                case "salt lake", "prismatic spring", "terraces" -> 0;
                default -> 1;
            };
        }

        boolean saltLake(String name, List<String> kit, double shapeX, double shapeZ, double shapeStretch) {
            if (first(Form.LAKE) == null) {
                // the lake the main thing: an ellipse drawn out along the patch, on dry ground off the streams, its
                // water at the lowest ground it covers; the largest of a few ways it could lie
                Site geo = new Site(x, z, r, s.kind, s.ground, false);
                geo.axisX = shapeX;
                geo.axisZ = shapeZ;
                geo.stretch = shapeStretch;
                double bestArea = 0.0;
                Pool best = null;
                for (long t = 0; t < 6; t++) {
                    double ang = Math.atan2(shapeZ, shapeX) + 0.5 * (u(60 + t) - 0.5);
                    double axX = Math.cos(ang), axZ = Math.sin(ang);
                    double stretch = 1.3 + 0.3 * u(70 + t);
                    double cx, cz;
                    if (t == 0) {
                        cx = x;
                        cz = z;
                    } else {
                        cx = x + r * 0.1 * (u(80 + t) - 0.5);
                        cz = z + r * 0.1 * (u(90 + t) - 0.5);
                    }
                    double la = r * (0.76 + 0.06 * u(100 + t));
                    while (la >= r * 0.62) {
                        Integer level = fits(geo, cx, cz, axX, axZ, stretch, la);
                        if (level != null) {
                            double area = la * la / stretch;
                            if (best == null || area > bestArea) {
                                bestArea = area;
                                best = new Pool(cx, cz, la, 3, level, false, Form.LAKE, 0, false, axX, axZ, stretch);
                            }
                            break;
                        }
                        la *= 0.94;
                    }
                }
                if (best != null) {
                    spots.add(new Spot(best.x, best.z, best.r));
                    pools.add(best.withGroup(group));
                    group += 1;
                }
            }
            boolean lake = first(Form.LAKE) != null;
            if (name.equals("mud shore") && lake) {
                s.mudShore = true;
                if (!kit.contains("salt lake")) kit.add("salt lake");
            }
            return lake;
        }

        boolean prismatic(String name, List<String> kit) {
            if (first(Form.PRISMATIC) == null) {
                // (4 to 7: a small patch's spring)
                double sr = 4.0 + 3.0 * u(20);
                double[] p = spot(sr * 3.0);
                if (p != null) {
                    double[] g = grad(p[0], p[1]);
                    s.fan = new double[] {g[0], g[1], Ops.clamp(g[2] / 3.0, 0.3, 1.0)};
                    if (add(pool(p[0], p[1], sr, 3, levelAt(p[0], p[1]), false, Form.PRISMATIC)) && name.equals("terraces"))
                        kit.add("prismatic spring");
                }
            }
            Pool sp = first(Form.PRISMATIC);
            if (sp == null) return false;
            if (name.equals("prismatic spring")) return true;
            // travertine terraces down the slope below the spring, where the ground falls 0.6 or more over 16 blocks:
            // shelves of 2 to 4 lobes run together, each a block or more under the last
            double dirX = s.fan[0], dirZ = s.fan[1];
            double tx = sp.x + dirX * (sp.r * 1.1 + 3.0), tz = sp.z + dirZ * (sp.r * 1.1 + 3.0);
            double[] g0 = grad(tx, tz);
            double tdirX = g0[0], tdirZ = g0[1], tlen = g0[2];
            int lobes = 0;
            if (tlen >= 0.6) {
                int level = sp.level;
                double prevLr = 0.0;
                for (long k = 0; k < 5 + (long) (u(21) * 5.0); k++) {
                    double lr = 1.6 + 0.8 * u(1000 + k);
                    if (k > 0) {
                        double[] gd = grad(tx, tz);
                        if (gd[2] > 0.3) {
                            double mx = 0.6 * tdirX + 0.4 * gd[0], mz = 0.6 * tdirZ + 0.4 * gd[1];
                            double l = Ops.max(Ops.hypot(mx, mz), 1e-6);
                            tdirX = mx / l;
                            tdirZ = mz / l;
                        }
                        double step = prevLr + lr * 1.1 + 1.2;
                        tx = tx + tdirX * step;
                        tz = tz + tdirZ * step;
                    }
                    level = Math.min(level - 1, levelAt(tx, tz) + 1);
                    long n = 2 + (long) (u(1100 + k) * 3.0);
                    int placed = 0;
                    for (long i = 0; i < n; i++) {
                        double lat = ((double) i - (double) (n - 1) / 2.0) * 1.5 * lr + 0.8 * (u(1200 + 8 * k + i) - 0.5);
                        double px = tx - tdirZ * lat, pz = tz + tdirX * lat;
                        double pr = lr * (0.85 + 0.25 * u(1300 + 8 * k + i));
                        Pool t = pool(px, pz, pr, 0, level, false, Form.TERRACE).withGroup(group);
                        if (inside(px, pz, pr) && dry(px, pz, pr) && clear(pools, t)) {
                            pools.add(t);
                            placed += 1;
                        }
                    }
                    group += 1;
                    if (placed == 0) break;
                    lobes += placed;
                    prevLr = lr * 1.1;
                    spots.add(new Spot(tx, tz, lr * 2.0));
                }
            }
            return lobes > 0;
        }

        boolean geysers() {
            long n = s.kind == Kind.ICELAND ? 1 + (long) (u(30) * 3.0) : 1 + (long) (u(30) * 4.0);
            long made = 0;
            for (long k = 0; k < n + 3; k++) {
                if (made >= n) break;
                double[] p = spot(16.0);
                if (p == null) break;
                double gr = 2.5 + 1.5 * u(3000 + k);
                // (the basin on its cone, its water two blocks over the ground)
                Pool base = pool(p[0], p[1], gr, 1, levelAt(p[0], p[1]) + 2, true, Form.GEYSER);
                Pool gy = new Pool(base.x, base.z, base.r, base.depth, base.level, base.hot, base.form, base.group,
                        u(3100 + k) < 0.2, base.axisX, base.axisZ, base.stretch);
                if (add(gy)) {
                    made += 1;
                    double[] g = grad(p[0], p[1]);
                    double len = 14.0 + 16.0 * u(3200 + k);
                    double p0x = p[0] + g[0] * (gr + 4.0), p0z = p[1] + g[1] * (gr + 4.0);
                    double bend = 0.5 * (u(3300 + k) - 0.5);
                    double d2x = g[0] * Math.cos(bend) - g[1] * Math.sin(bend);
                    double d2z = g[0] * Math.sin(bend) + g[1] * Math.cos(bend);
                    s.channels.add(new Channel(p0x, p0z, p0x + d2x * len, p0z + d2z * len));
                }
            }
            return made > 0;
        }

        boolean pillars() {
            Pool lake = first(Form.LAKE);
            for (long k = 0; k < 4 + (long) (u(39) * 6.0); k++) {
                double px, pz;
                if (lake != null && u(8600 + k) < 0.7) {
                    // about the lake's edge, in and out of the water
                    double ang = TAU * u(8700 + k);
                    double d = reachToward(lake, Math.cos(ang), Math.sin(ang)) / 1.25 * (0.85 + 0.25 * u(8800 + k));
                    px = lake.x + d * Math.cos(ang);
                    pz = lake.z + d * Math.sin(ang);
                } else {
                    double[] p = zoneAt(8900 + 2 * k);
                    px = p[0];
                    pz = p[1];
                }
                double pr = 0.6 + 0.8 * u(9000 + k);
                if (!inside(px, pz, pr)) continue;
                boolean apart = true;
                for (Pillar q : s.pillars)
                    if (!(dist(q.x(), q.z(), px, pz) > q.r() + pr + 2.0)) {
                        apart = false;
                        break;
                    }
                if (apart) s.pillars.add(new Pillar(px, pz, pr, 2 + (int) (u(9100 + k) * 5.0)));
            }
            return !s.pillars.isEmpty();
        }

        boolean fissures() {
            for (long k = 0; k < 2 + (long) (u(40) * 3.0); k++) {
                double[] p0 = zoneAt(9200 + 2 * k);
                double len = 8.0 + 12.0 * u(9300 + k);
                double dir = TAU * u(9400 + k);
                double p1x = p0[0] + len * Math.cos(dir), p1z = p0[1] + len * Math.sin(dir);
                // (clear of the pools, their rims and the steam)
                boolean far = true;
                for (Pool q : pools)
                    if (!(lineDist(q.x, q.z, p0[0], p0[1], p1x, p1z) > q.r + 6.0)) {
                        far = false;
                        break;
                    }
                if (far)
                    for (double[] v : s.steam)
                        if (!(lineDist(v[0], v[1], p0[0], p0[1], p1x, p1z) > 4.0)) {
                            far = false;
                            break;
                        }
                if (far && inside(p0[0], p0[1], 2.0) && inside(p1x, p1z, 2.0) && dry(p0[0], p0[1], 2.0)
                        && dry(p1x, p1z, 2.0))
                    s.fissures.add(new Fissure(p0[0], p0[1], p1x, p1z,
                            Math.min(levelAt(p0[0], p0[1]), levelAt(p1x, p1z))));
            }
            return !s.fissures.isEmpty();
        }
    }

    /** The sites whose patch may reach block x z. */
    public static List<Site> sitesNear(World world, int x, int z) {
        List<Site> v = new ArrayList<>();
        for (int pass = 0; pass < 2; pass++) {
            boolean loneCell = pass == 1;
            int cell = loneCell ? LONE_CELL : CELL;
            int cx = Math.floorDiv(x, cell), cz = Math.floorDiv(z, cell);
            for (int dz = -1; dz <= 1; dz++)
                for (int dx = -1; dx <= 1; dx++) {
                    Site s = loneCell ? lone(world, cx + dx, cz + dz) : site(world, cx + dx, cz + dz);
                    if (s != null && Ops.hypot(s.x - (double) x, s.z - (double) z) < s.r * 1.4 + 32.0) v.add(s);
                }
        }
        return v;
    }

    /** How far block x z is out in a site's patch: under 1 inside (its edge wobbles, Iceland's most). */
    public static double reach(long seed, Site s, double x, double z) {
        if (s.lone) return Ops.hypot(s.x - x, s.z - z) / s.r;
        double[] o = outline(seed, s, x, z);
        return o[0] / (s.r * o[1]);
    }

    /**
     * Block x z's distance from a site's middle (drawn out along its axis for the Dead Sea, its area the same) and the
     * edge's wobble there: {d, wob}.
     */
    static double[] outline(long seed, Site s, double x, double z) {
        double dx = x - s.x, dz = z - s.z;
        double d;
        if (s.stretch == 1.0) {
            d = Ops.hypot(dx, dz);
        } else {
            double k = Math.sqrt(s.stretch);
            double u = dx * s.axisX + dz * s.axisZ, v = dz * s.axisX - dx * s.axisZ;
            d = Ops.hypot(u / k, v * k);
        }
        double wob;
        if (s.kind == Kind.ICELAND) {
            wob = 1.0 + 0.3 * Ops.fbm(seed ^ 0x6E08L, x, z, 60.0, 2);
        } else if (s.kind == Kind.DEAD_SEA) {
            wob = 1.0 + 0.3 * Ops.fbm(seed ^ 0x6E08L, x, z, 110.0, 2) + 0.08 * Ops.fbm(seed ^ 0x6E18L, x, z, 25.0, 2);
        } else {
            wob = 1.0 + 0.22 * Ops.fbm(seed ^ 0x6E08L, x, z, 60.0, 2);
        }
        return new double[] {d, wob};
    }

    /** How many blocks block x z lies out past a site's wobbling edge (negative inside). */
    public static double edge(long seed, Site s, double x, double z) {
        if (s.lone) return Ops.hypot(s.x - x, s.z - z) - s.r;
        double[] o = outline(seed, s, x, z);
        return o[0] - s.r * o[1];
    }

    /**
     * The treeline about the patches: no tree from within 8 blocks of a patch's edge, then the chance a tree is kept
     * rising to all over the next 13 blocks, where that ramp starts 8 to 14 blocks out, wandering along the edge.
     * Whether a tree rooted at x z is kept.
     */
    public static boolean treeKept(World world, int x, int z) {
        final double CROWN = 8.0, RAMP = 13.0;
        double fx = x, fz = z;
        long seed = world.seed();
        List<Site> near = sitesNear(world, x, z);
        if (near.isEmpty()) return true;
        double d = Double.NaN;
        for (Site s : near) {
            double e = edge(seed, s, fx, fz);
            if (Double.isNaN(d) || Double.compare(e, d) < 0) d = e;
        }
        // 8 to 14 blocks out, wandering along the edge
        double start = CROWN + 3.0 * (1.0 + Ops.clamp(Ops.fbm(seed ^ 0x7EE1L, fx, fz, 24.0, 2), -1.0, 1.0));
        if (d < start) return false;
        double t = Ops.min((d - start) / RAMP, 1.0);
        double chance = t * t * (3.0 - 2.0 * t);
        double u = (double) (Ops.mix4(seed, 0x7EE3L, x, z) >>> 11) / (double) (1L << 53);
        return u < chance;
    }

    /** The patch's kind at block x z, or null if it is in none. */
    public static Kind at(World world, int x, int z) {
        for (Site s : sitesNear(world, x, z))
            if (reach(world.seed(), s, x, z) < 1.0) return s.kind;
        return null;
    }

    static double lineDist(double px, double pz, double ax, double az, double bx, double bz) {
        double dx = bx - ax, dz = bz - az;
        double t = Ops.clamp(((px - ax) * dx + (pz - az) * dz) / Ops.max(dx * dx + dz * dz, 1e-9), 0.0, 1.0);
        return Ops.hypot(px - ax - t * dx, pz - az - t * dz);
    }

    /**
     * How far out a pool's edge column x z is (under 1 in its water), and the pool's radius that way (blocks): {e,
     * rad}. Its edge wobbles (the lake a lot, the prismatic spring least), and a drawn-out pool is an ellipse.
     */
    static double[] poolGeo(long seed, Pool p, double fx, double fz) {
        double w, scale;
        switch (p.form) {
            case LAKE -> {
                w = 0.2;
                scale = p.r * 0.5;
            }
            case PRISMATIC -> {
                w = 0.08;
                scale = 6.0;
            }
            case GEYSER, MUD_POT -> {
                w = 0.06;
                scale = 3.0;
            }
            default -> {
                w = 0.12;
                scale = 4.0;
            }
        }
        double wob = 1.0 + w * Ops.fbm(seed ^ 0x6E0BL, fx, fz, scale, 2);
        double dx = fx - p.x, dz = fz - p.z;
        double d = Ops.hypot(dx, dz);
        double rad;
        if (p.stretch == 1.0) {
            rad = p.r;
        } else {
            // (the ellipse's half-width r / stretch across its axis)
            double u = dx * p.axisX + dz * p.axisZ, v = dz * p.axisX - dx * p.axisZ;
            double q = Ops.hypot(u / p.r, v * p.stretch / p.r);
            rad = q > 1e-9 ? d / q : p.r / p.stretch;
        }
        return new double[] {d / (rad * wob), rad * wob};
    }

    static double poolE(long seed, Pool p, double fx, double fz) {
        return poolGeo(seed, p, fx, fz)[0];
    }

    /** How many blocks column x z lies out past a pool's edge (negative in its water). */
    public static double poolOut(long seed, Pool p, double x, double z) {
        double[] g = poolGeo(seed, p, x, z);
        return (g[0] - 1.0) * g[1];
    }

    /** The rim band about a pool, past its edge (1), for its radius that way. */
    static double rimOf(Pool p, double rad) {
        return 1.0 + (p.form == Form.LAKE ? 3.2 : 1.6) / rad;
    }

    /**
     * The highest the ground may stand at column x z about the pools: a rim is cut down to a block over the highest
     * water it holds, and past the rims the banks rise 3 blocks in 4 from there (the Dead Sea's lake: shore terraces, 2
     * blocks every 6). {@link Integer#MIN_VALUE} for Rust's None: in a pool's water, or away from the pools.
     */
    static int bank(long seed, Site s, double fx, double fz) {
        boolean hasRim = false, hasCap = false;
        int rim = 0, cap = 0;
        for (Pool p : s.pools) {
            double[] g = poolGeo(seed, p, fx, fz);
            double e = g[0], rad = g[1];
            if (e < 1.0) return Integer.MIN_VALUE;
            double r = rimOf(p, rad);
            if (e < r) {
                rim = hasRim ? Math.max(rim, p.level + 1) : p.level + 1;
                hasRim = true;
            } else {
                double b = (e - r) * rad;
                boolean has;
                int h;
                if (p.form == Form.LAKE) {
                    has = b < 90.0;
                    h = p.level + 1 + 2 * (int) Math.floor(b / 6.0);
                } else {
                    has = b < 16.0;
                    h = p.level + 1 + (int) Math.floor(0.75 * b);
                }
                if (has) {
                    cap = hasCap ? Math.min(cap, h) : h;
                    hasCap = true;
                }
            }
        }
        return hasRim ? rim : hasCap ? cap : Integer.MIN_VALUE;
    }

    private static void put(List<Placed> out, int x, int y, int z, String block) {
        out.add(new Placed(x, y, z, block));
    }

    /**
     * The blocks for column x z of a site's patch, whose ground's top block is at y {@code g}, set in this order
     * (Rust's {@code Vec<(i32, &str)>}, here with the column's x z). {@code sulfur}: sulfur caves lie under it. Where
     * the ground stands over the banks about the pools ({@code bank}), it is cut down to them first.
     */
    public static List<Placed> column(long seed, Site s, int x, int z, int g, boolean sulfur, float toWater) {
        double fx = (double) x + 0.5, fz = (double) z + 0.5;
        double d = reach(seed, s, fx, fz);
        if (d < 1.0) {
            int c = bank(seed, s, fx, fz);
            if (c != Integer.MIN_VALUE && g > c) {
                // (the cut eases off over the patch's last 30 blocks (a lone spring's last 4), to none at its edge)
                double ease = Ops.clamp((s.r * (1.0 - d)) / Ops.min(0.4 * s.r, 30.0), 0.0, 1.0);
                boolean near = false;
                for (Pool p : s.pools)
                    if (poolOut(seed, p, fx, fz) < 4.0) {
                        near = true;
                        break;
                    }
                if (!near) c = c + (int) Ops.round((double) (g - c) * (1.0 - ease));
                if (g > c) {
                    List<Placed> out = new ArrayList<>();
                    for (int y = g; y >= c + 1; y--) put(out, x, y, z, "minecraft:air");
                    List<Placed> rest = columnOn(seed, s, x, z, c, sulfur, toWater);
                    if (rest.isEmpty()) {
                        // (the land about it showing through, cut down: its own kind of top)
                        put(out, x, c, z, s.kind == Kind.DEAD_SEA ? "minecraft:sand" : "minecraft:grass_block");
                    }
                    out.addAll(rest);
                    return out;
                }
            }
        }
        return columnOn(seed, s, x, z, g, sulfur, toWater);
    }

    private static boolean inZone(long seed, Site s, Zone zone, double fx, double fz) {
        for (ZoneAt q : s.zones)
            if (q.zone() == zone
                    && dist(fx, fz, q.x(), q.z()) / (q.r() * (1.0 + 0.25 * Ops.fbm(seed ^ 0x6E11L, fx, fz, 12.0, 2))) < 1.0)
                return true;
        return false;
    }

    static List<Placed> columnOn(long seed, Site s, int x, int z, int g, boolean sulfur, float toWater) {
        double fx = (double) x + 0.5, fz = (double) z + 0.5;
        double d = reach(seed, s, fx, fz);
        List<Placed> out = new ArrayList<>();
        if (d >= 1.0) return out;
        double n = Ops.fbm(seed ^ 0x6E09L, fx, fz, 7.0, 2);
        double m = Ops.fbm(seed ^ 0x6E0AL, fx, fz, 19.0, 2);
        double speck = unit(seed, x, z, 11);
        // the patch's ragged edge: 0 inside it, rising to 1 at the very edge
        double feather;
        if (s.lone) feather = (d - 0.45) / 0.55;
        else if (s.kind == Kind.DEAD_SEA)
            feather = 1.0 - (1.0 - d) * s.r / (25.0 + 25.0 * Ops.clamp(0.5 + 0.5 * m, 0.0, 1.0));
        else feather = 1.0 - (1.0 - d) * s.r / (15.0 + 10.0 * Ops.clamp(0.5 + 0.5 * m, 0.0, 1.0));
        String sinter = s.kind == Kind.ICELAND ? "minecraft:diorite" : "minecraft:calcite";
        String under = s.kind == Kind.ICELAND ? "minecraft:tuff"
                : s.kind == Kind.YELLOWSTONE ? "minecraft:diorite" : "minecraft:calcite";
        Pool lake = null;
        for (Pool p : s.pools)
            if (p.form == Form.LAKE) {
                lake = p;
                break;
            }
        // a salt pillar: calcite from under the lake's floor (or the ground) to its height, a quartz cap
        for (Pillar pl : s.pillars) {
            if (dist(fx, fz, pl.x(), pl.z()) < pl.r()) {
                int base, top;
                if (lake != null && dist(fx, fz, lake.x, lake.z) < lake.r * 1.5) {
                    base = Math.min(lake.level - lake.depth - 2, g - 1);
                    top = Math.max(g, lake.level) + pl.h();
                } else {
                    base = g - 1;
                    top = g + pl.h();
                }
                for (int y = base; y < top; y++) put(out, x, y, z, "minecraft:calcite");
                put(out, x, top, z, "minecraft:smooth_quartz");
                return out;
            }
        }
        // a pool, or a pool's rim
        Pool hit = null;
        double e = 0.0;
        for (Pool p : s.pools) {
            double pe = poolE(seed, p, fx, fz);
            if (pe < 1.0) {
                hit = p;
                e = pe;
                break;
            }
        }
        if (hit != null) {
            Pool p = hit;
            int depth = p.depth;
            int low = Math.min(p.level - p.depth - 2, g);
            switch (p.form) {
                case PRISMATIC -> depth = e < 0.5 ? 3 : e < 0.72 ? 1 : 0;
                case LAKE -> {
                    // white crust shelves stepping into the lake: flush with the water, a block of water over crust
                    // inside them (in blocks from its edge: crust shelves at the water, a shallow band, deep in the
                    // middle)
                    double inn = (1.0 - e) * poolGeo(seed, p, fx, fz)[1];
                    double sh = Ops.fbm(seed ^ 0x6E0EL, fx, fz, 6.0, 2);
                    depth = 3 + (int) Ops.min(Math.floor(inn / 25.0), 3.0);
                    low = Math.min(p.level - depth - 2, g);
                    if (inn < 3.0 + 6.0 * Ops.max(sh, 0.0) && sh > 0.0) {
                        for (int y = Math.min(p.level - 3, g); y < p.level; y++) put(out, x, y, z, under);
                        put(out, x, p.level, z, speck < 0.3 ? "minecraft:smooth_quartz" : "minecraft:calcite");
                        for (int y = p.level + 1; y <= Math.max(g, p.level + 1) + 2; y++) put(out, x, y, z, "minecraft:air");
                        return out;
                    }
                    if (inn < 9.0 + 4.0 * sh) depth = 0;
                }
                case GEYSER -> {
                    low = Math.min(p.level - 7, g);
                    if (x == (int) Math.floor(p.x) && z == (int) Math.floor(p.z)) {
                        // the vent: lava or magma, potent sulfur over it, three blocks of water over that
                        for (int y = low; y < p.level - 4; y++) put(out, x, y, z, under);
                        put(out, x, p.level - 4, z, p.continuous ? "minecraft:lava" : "minecraft:magma_block");
                        put(out, x, p.level - 3, z, p.continuous ? "minecraft:potent_sulfur[potent_sulfur_state=continuous]"
                                : "minecraft:potent_sulfur[potent_sulfur_state=dormant]");
                        for (int y = p.level - 2; y <= p.level; y++) put(out, x, y, z, "minecraft:water");
                        for (int y = p.level + 1; y <= Math.max(g, p.level + 1) + 2; y++) put(out, x, y, z, "minecraft:air");
                        return out;
                    }
                    depth = e < 0.6 ? 1 : 0;
                }
                case MUD_POT -> {
                    // mud flush with the water's level, a bubbling eye in the middle
                    for (int y = Math.min(p.level - 3, g); y < p.level - 1; y++) put(out, x, y, z, under);
                    if (e < 0.35) {
                        put(out, x, p.level - 1, z, "minecraft:magma_block");
                        put(out, x, p.level, z, "minecraft:bubble_column[drag=true]");
                    } else {
                        put(out, x, p.level - 1, z, "minecraft:mud");
                        put(out, x, p.level, z, "minecraft:mud");
                    }
                    for (int y = p.level + 1; y <= Math.max(g, p.level + 1) + 2; y++) put(out, x, y, z, "minecraft:air");
                    return out;
                }
                default -> {}
            }
            int floor = p.level - depth;
            // (the ground under the water's floor up to it; the banks above the level cut away)
            for (int y = Math.min(low, floor - 2); y < floor; y++) put(out, x, y, z, under);
            String bed;
            if (p.form == Form.MAGMA) bed = "minecraft:magma_block";
            else if (p.form == Form.GEYSER) bed = sinter;
            else if (s.kind == Kind.DEAD_SEA) bed = "minecraft:calcite";
            else if (s.kind == Kind.ICELAND) bed = "minecraft:tuff";
            else if (p.form == Form.PRISMATIC)
                bed = e < 0.5 ? "minecraft:light_blue_terracotta" : e < 0.72 ? "minecraft:diorite" : "minecraft:calcite";
            else if (p.form == Form.PLAIN && e < 0.5) bed = "minecraft:light_blue_terracotta";
            else bed = "minecraft:calcite";
            boolean bubbling = p.form == Form.MAGMA || (p.hot && p.form == Form.PLAIN && e < 0.45);
            put(out, x, floor - 1, z, bubbling ? "minecraft:magma_block" : bed);
            for (int y = floor; y <= p.level; y++)
                put(out, x, y, z, bubbling ? "minecraft:bubble_column[drag=true]" : "minecraft:water");
            for (int y = p.level + 1; y <= Math.max(g, p.level + 1) + 2; y++) put(out, x, y, z, "minecraft:air");
            return out;
        }
        // the rim: a block over the highest water it holds, wherever the ground is lower (no pool spills; where two
        // terraces' rims meet, the upper one's)
        Pool held = null;
        double heldK = 0.0;
        int low = Integer.MAX_VALUE;
        for (Pool p : s.pools) {
            double pe = poolE(seed, p, fx, fz);
            double rim = rimOf(p, poolGeo(seed, p, fx, fz)[1]);
            if (pe < rim) {
                low = Math.min(low, p.level - (p.form == Form.GEYSER ? 6 : 0));
                if (held == null || p.level > held.level) {
                    held = p;
                    heldK = (pe - 1.0) / (rim - 1.0);
                }
            }
        }
        if (held != null) {
            Pool p = held;
            double k = heldK;
            String colour;
            if (p.form == Form.MUD_POT) colour = "minecraft:mud";
            else if (s.kind == Kind.YELLOWSTONE && p.form == Form.PRISMATIC)
                colour = sulfur && n > 0.2 ? "minecraft:sulfur" : "minecraft:yellow_terracotta";
            else if (s.kind == Kind.YELLOWSTONE && p.form == Form.TERRACE) {
                // travertine: banded down the water's path: white on the shelves nearest the vent, then cream, yellow
                // and orange further down; each lip's outer edge a shade further on than its inner
                int top = Integer.MIN_VALUE;
                boolean any = false;
                for (Pool q : s.pools)
                    if (q.form == Form.TERRACE) {
                        top = any ? Math.max(top, q.level) : q.level;
                        any = true;
                    }
                if (!any) top = p.level;
                double band = (double) (top - p.level) + (k < 0.45 ? 0.0 : 0.7) + 0.5 * n;
                colour = band < 0.9 ? "minecraft:calcite" : band < 2.0 ? "minecraft:white_terracotta"
                        : band < 3.2 ? "minecraft:yellow_terracotta" : "minecraft:orange_terracotta";
            } else if (s.kind == Kind.YELLOWSTONE && p.form == Form.GEYSER) {
                colour = k < 0.35 && n > 0.1 ? "minecraft:yellow_terracotta"
                        : k > 0.45 ? "minecraft:white_terracotta" : "minecraft:calcite";
            } else if (s.kind == Kind.ICELAND && p.form == Form.GEYSER) {
                colour = k < 0.35 && n > 0.2 ? "minecraft:yellow_terracotta" : "minecraft:diorite";
            } else if (s.kind == Kind.YELLOWSTONE) {
                colour = sulfur && n > 0.2 ? "minecraft:sulfur" : k < 0.4 ? "minecraft:orange_terracotta"
                        : n > 0.0 ? "minecraft:yellow_terracotta" : "minecraft:brown_terracotta";
            } else if (s.kind == Kind.ICELAND) {
                colour = "minecraft:smooth_basalt";
            } else {
                colour = speck < 0.3 ? "minecraft:smooth_quartz" : "minecraft:calcite";
            }
            int to = Math.max(p.level + 1, g);
            for (int y = Math.min(g - 1, low); y < to; y++) put(out, x, y, z, under);
            put(out, x, to, z, colour);
            for (int y = to + 1; y <= to + 3; y++) put(out, x, y, z, "minecraft:air");
            return out;
        }
        // a steam vent: a lit signal fire (over hay, for the tall smoke) under the ground's top block
        double steam = Double.MAX_VALUE;
        for (double[] v : s.steam) steam = Ops.min(steam, dist(v[0], v[1], fx, fz));
        if (steam < 0.75) {
            put(out, x, g - 3, z, under);
            put(out, x, g - 2, z, "minecraft:hay_block");
            put(out, x, g - 1, z, "minecraft:campfire[lit=true,signal_fire=true]");
            put(out, x, g, z, s.kind == Kind.ICELAND ? "minecraft:tuff" : "minecraft:yellow_terracotta");
            return out;
        }
        // a fissure: lava a block under the ground, magma under it
        for (Fissure f : s.fissures) {
            double dl = lineDist(fx, fz, f.ax(), f.az(), f.bx(), f.bz());
            int lvl = f.level();
            if (dl < 0.75 && g > lvl) {
                put(out, x, lvl - 1, z, "minecraft:magma_block");
                put(out, x, lvl, z, "minecraft:lava");
                for (int y = lvl + 1; y <= g + 1; y++) put(out, x, y, z, "minecraft:air");
                return out;
            }
            if (dl < 2.2) {
                // (its lips: solid at least a block over the lava, so it never runs out)
                int to = Math.max(g, lvl + 1);
                for (int y = Math.min(g - 1, lvl - 1); y < to; y++) put(out, x, y, z, "minecraft:magma_block");
                put(out, x, to, z, n > 0.0 ? "minecraft:blackstone" : "minecraft:basalt");
                return out;
            }
        }
        // a dead snag
        for (Snag sn : s.snags) {
            if (x == (int) Math.floor(sn.x()) && z == (int) Math.floor(sn.z())) {
                for (int y = g + 1; y <= g + sn.h(); y++) put(out, x, y, z, sn.log());
                return out;
            }
        }
        // a geyser's sinter cone: up to a block over its water at the rim, falling away a block every two, never more
        // than CONE_OVER over the ground
        int cone = Integer.MIN_VALUE;
        for (Pool p : s.pools) {
            if (p.form != Form.GEYSER) continue;
            double outOf = Ops.hypot(p.x - fx, p.z - fz) - (p.r + 1.6);
            if (outOf >= 0.0 && outOf < CONE_REACH) cone = Math.max(cone, p.level + 1 - (int) Math.ceil(outOf * 0.55));
        }
        cone = Math.min(cone, g + CONE_OVER);
        if (cone > g) {
            for (int y = g - 1; y < cone; y++) put(out, x, y, z, sinter);
            // (its top streaked with the runoff's colours in patches, not flecked)
            double streak = Ops.fbm(seed ^ 0x6E1AL, fx, fz, 5.0, 2);
            put(out, x, cone, z, streak > 0.35 ? "minecraft:orange_terracotta" : streak > 0.2 ? "minecraft:yellow_terracotta" : sinter);
            return out;
        }
        // the ground
        String base;
        if (s.kind == Kind.ICELAND) {
            if (inZone(seed, s, Zone.FUMAROLES, fx, fz)) {
                base = n > 0.3 || (sulfur && n > 0.1) ? "minecraft:sulfur"
                        : steam < 2.5 || n < -0.2 ? "minecraft:gravel" : "minecraft:tuff";
            } else if (inZone(seed, s, Zone.BLACK_SAND, fx, fz)) {
                base = n > -0.25 ? "minecraft:black_concrete_powder" : "minecraft:gravel";
            } else if (inZone(seed, s, Zone.MOSS, fx, fz) && speck < 0.9) {
                base = "minecraft:moss_block";
            } else if (sulfur && n > 0.4 && d < 0.6) {
                base = "minecraft:sulfur";
            } else if (s.lone) {
                base = d < 0.5 ? "minecraft:smooth_basalt" : "minecraft:tuff";
            } else if (n > 0.2) {
                base = "minecraft:basalt";
            } else if (n > -0.1) {
                base = "minecraft:smooth_basalt";
            } else if (m > 0.15) {
                base = "minecraft:blackstone";
            } else if (d > 0.6 && m < -0.2) {
                base = "minecraft:moss_block";
            } else {
                base = "minecraft:tuff";
            }
        } else if (s.kind == Kind.YELLOWSTONE) {
            if (inZone(seed, s, Zone.FUMAROLES, fx, fz)) {
                base = n > 0.1 || (sulfur && n > -0.1) ? "minecraft:sulfur"
                        : steam < 2.5 || n > -0.2 ? "minecraft:yellow_terracotta" : "minecraft:calcite";
            } else if (s.lone) {
                base = d < 0.5 ? "minecraft:orange_terracotta" : "minecraft:calcite";
            } else if (n > 0.05 || speck < 0.3) {
                base = "minecraft:calcite";
            } else if (n > -0.3) {
                base = "minecraft:diorite";
            } else if (m > 0.0) {
                base = "minecraft:white_terracotta";
            } else {
                base = "minecraft:light_gray_terracotta";
            }
        } else {
            base = speck < 0.04 ? "minecraft:smooth_quartz" : n > 0.0 ? "minecraft:white_concrete_powder" : "minecraft:calcite";
        }
        String top = base;
        int h = 0;
        // coloured runoff: the prismatic spring's fan, the geysers' channels
        Pool spring = null;
        for (Pool p : s.pools)
            if (p.form == Form.PRISMATIC) {
                spring = p;
                break;
            }
        if (spring != null) {
            Pool p = spring;
            double vx = fx - p.x, vz = fz - p.z;
            double dd = Ops.hypot(vx, vz);
            double beyond = dd - (p.r + 1.6);
            if (beyond >= 0.0) {
                double c = Ops.max((vx * s.fan[0] + vz * s.fan[1]) / Ops.max(dd, 1e-6), 0.0);
                double ext = p.r * (0.5 + 2.5 * s.fan[2] * Math.pow(c, 1.5))
                        * (1.0 + 0.35 * Ops.fbm(seed ^ 0x6E0FL, fx, fz, 5.0, 2));
                double t = beyond / Ops.max(ext, 0.5);
                if (t < 1.0 && !(t > 0.7 && speck < (t - 0.7) / 0.3)) {
                    top = t < 0.3 ? (sulfur && n > 0.2 ? "minecraft:sulfur" : "minecraft:yellow_terracotta")
                            : t < 0.65 ? "minecraft:orange_terracotta" : "minecraft:brown_terracotta";
                }
            }
        }
        for (Channel ch : s.channels) {
            double dl = lineDist(fx, fz, ch.ax(), ch.az(), ch.bx(), ch.bz());
            double wid = 1.0 + 0.6 * Ops.fbm(seed ^ 0x6E12L, fx, fz, 6.0, 2);
            if (dl < wid) {
                // (yellow by the geyser, orange, then brown down the channel)
                double t = dist(fx, fz, ch.ax(), ch.az()) / Ops.max(dist(ch.ax(), ch.az(), ch.bx(), ch.bz()), 1.0);
                top = t < 0.25 ? "minecraft:yellow_terracotta" : t < 0.65 ? "minecraft:orange_terracotta"
                        : "minecraft:brown_terracotta";
            }
        }
        // the Dead Sea: its mud shore about the lake, its polygon crust (raised ridges where the cells meet)
        if (s.kind == Kind.DEAD_SEA) {
            if (s.mudShore && lake != null) {
                // (in stretches along the shore)
                double o = poolOut(seed, lake, fx, fz);
                if (o < 3.2 + 5.0 + 3.0 * Ops.fbm(seed ^ 0x6E13L, fx, fz, 9.0, 2)
                        && Ops.fbm(seed ^ 0x6E19L, fx, fz, 45.0, 2) > 0.05)
                    top = speck < 0.15 ? "minecraft:packed_mud" : "minecraft:mud";
            }
            // the salt cracked into polygons 4 to 8 across, their cracks a ridge a block proud; a smooth band of salt
            // along the lake's shore
            boolean shore = lake != null && poolOut(seed, lake, fx, fz) < 7.0 + 3.0 * n;
            if (top.equals(base) && !shore) {
                double cell = 6.0;
                long gx = (long) Math.floor(fx / cell), gz = (long) Math.floor(fz / cell);
                double d1 = Double.MAX_VALUE, d2 = Double.MAX_VALUE;
                long ownX = 0, ownZ = 0;
                for (long oz = -1; oz <= 1; oz++)
                    for (long ox = -1; ox <= 1; ox++) {
                        long cx = gx + ox, cz = gz + oz;
                        double px = ((double) cx + unit(seed, cx, cz, 77)) * cell;
                        double pz = ((double) cz + unit(seed, cx, cz, 78)) * cell;
                        double dd = Ops.hypot(px - fx, pz - fz);
                        if (dd < d1) {
                            d2 = d1;
                            d1 = dd;
                            ownX = cx;
                            ownZ = cz;
                        } else if (dd < d2) {
                            d2 = dd;
                        }
                    }
                if (d2 - d1 < 0.8) {
                    top = speck < 0.25 ? "minecraft:smooth_quartz" : "minecraft:diorite";
                    h = 1;
                } else {
                    top = unit(seed, ownX, ownZ, 79) < 0.6 ? "minecraft:white_concrete_powder" : "minecraft:calcite";
                }
            }
        }
        // Yellowstone's sinter spreads from its features and thins out between them, the land showing through
        if (s.kind == Kind.YELLOWSTONE && !s.lone && top.equals(base)) {
            double heat = 0.0;
            for (Spot sp : s.spots) heat = Ops.max(heat, 1.0 - dist(fx, fz, sp.x(), sp.z()) / (sp.r() + 28.0));
            double edge = heat + 0.3 * Ops.fbm(seed ^ 0x6E14L, fx, fz, 14.0, 2);
            if (edge < 0.12) return out;
            if (edge < 0.25) {
                if (speck > (edge - 0.12) / 0.13) return out;
                top = m > 0.0 ? "minecraft:coarse_dirt" : "minecraft:calcite";
            }
        }
        // the edge breaking up into outcrops (some a block proud), the fringe, and the land about it showing through
        if (feather > 0.0) {
            // (the Dead Sea's salt in broad patches, the land between them its own: no fringe band of sand)
            double o = s.kind == Kind.DEAD_SEA
                    ? 0.7 * Ops.fbm(seed ^ 0x6E0DL, fx, fz, 16.0, 2) + 0.3 * Ops.fbm(seed ^ 0x6E1AL, fx, fz, 5.0, 2)
                    : Ops.fbm(seed ^ 0x6E0DL, fx, fz, 5.0, 2);
            double th = -0.25 + feather;
            if (s.kind == Kind.DEAD_SEA && o <= th) return out;
            if (o > th) {
                if (o > th + 0.3 && s.kind != Kind.DEAD_SEA && !s.lone) h = 1;
                if (s.kind == Kind.YELLOWSTONE && top.equals(base)) top = "minecraft:calcite";
            } else if (Ops.fbm(seed ^ 0x6E10L, fx, fz, 9.0, 2) > -0.2 + 0.9 * feather || speck < 0.12 * (1.0 - feather)) {
                if (s.kind == Kind.ICELAND) top = m > 0.0 ? "minecraft:moss_block" : "minecraft:gravel";
                else if (s.kind == Kind.YELLOWSTONE) top = m > 0.0 ? "minecraft:coarse_dirt" : "minecraft:gravel";
                else top = m > 0.0 ? "minecraft:sand" : "minecraft:sandstone";
            } else {
                return out;
            }
        } else if (s.kind == Kind.ICELAND && !inZone(seed, s, Zone.BLACK_SAND, fx, fz)) {
            // the lava field lifting and falling a block or two; flush with the ground by a stream
            int near = (int) Math.max((float) Math.floor(toWater - 1.0f), 0.0f);
            h = Math.max(-near, Math.min(near, (int) Ops.round(1.7 * Ops.fbm(seed ^ 0x6E0CL, fx, fz, 18.0, 2))));
        }
        if (steam < 2.5 && s.kind == Kind.ICELAND && top.equals(base))
            top = speck < 0.5 ? "minecraft:gravel" : "minecraft:tuff";
        int gt = g + h;
        for (int y = g; y < gt; y++) put(out, x, y, z, under);
        put(out, x, gt - 1, z, under);
        put(out, x, gt, z, top);
        for (int y = gt + 1; y <= g; y++) put(out, x, y, z, "minecraft:air");
        return out;
    }
}
