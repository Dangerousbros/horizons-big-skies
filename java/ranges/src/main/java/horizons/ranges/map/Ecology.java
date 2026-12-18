package horizons.ranges.map;

import static horizons.ranges.map.Column.DRY;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * What grows where, chosen by Ranges from the map's own column rather than by vanilla's climate picker (port of
 * continents/ecology.rs).
 *
 * <ul>
 *   <li><b>Biomes</b> ({@link #surface}, the palette): every land column's surface biome is chosen here, from its
 *       climate zone and its place in the land. The choice reaches the game through the map's temperature field
 *       ({@link #temperatureField}, {@link #fieldValue}): near the surface it reads the biome's <i>code</i> (all at or
 *       above CODE_FLOOR, out of vanilla's range) instead of the temperature, and the biome source has one entry per
 *       code, so the multi-noise picker lands on it exactly there. Below SURFACE_DEPTH the caves keep vanilla's
 *       biomes; the sea keeps vanilla's.
 *   <li><b>Placed features</b> ({@link #placement}, {@link #allows}): a Ranges placed feature passes its
 *       {@code minecraft:biome} filter only where its rule holds too.
 * </ul>
 *
 * Rust's {@code Option<usize>} biome is an int here, -1 for None. Rust's {@code class} is {@link #klass}.
 */
public final class Ecology {
    private Ecology() {}

    /** Sea level (y): the water's surface is the top of the blocks under it. */
    public static final float SEA = 63.0f;
    /** Temperatures at or above this are codes, not temperatures. */
    public static final float CODE_FLOOR = 2.0f;
    /** The codes' spacing (the picker's quantization is 1/10000, so far apart). */
    public static final float CODE_STEP = 0.05f;
    /** The biome reaches this far below the ground (blocks); below, the caves' biomes are vanilla's. */
    public static final float SURFACE_DEPTH = 16.0f;

    /** Every biome the palette names, in code order (Rust's {@code B}; the index is the ordinal). */
    public enum B {
        PLAINS("minecraft:plains"),
        SUNFLOWER_PLAINS("minecraft:sunflower_plains"),
        FOREST("minecraft:forest"),
        FLOWER_FOREST("minecraft:flower_forest"),
        BIRCH_FOREST("minecraft:birch_forest"),
        OLD_GROWTH_BIRCH("minecraft:old_growth_birch_forest"),
        DARK_FOREST("minecraft:dark_forest"),
        DAPPLED_FOREST("minecraft:dappled_forest"),
        PALE_GARDEN("minecraft:pale_garden"),
        MEADOW("minecraft:meadow"),
        CHERRY_GROVE("minecraft:cherry_grove"),
        SWAMP("minecraft:swamp"),
        MANGROVE_SWAMP("minecraft:mangrove_swamp"),
        RIVER("minecraft:river"),
        FROZEN_RIVER("minecraft:frozen_river"),
        BEACH("minecraft:beach"),
        SNOWY_BEACH("minecraft:snowy_beach"),
        STONY_SHORE("minecraft:stony_shore"),
        MUSHROOM_FIELDS("minecraft:mushroom_fields"),
        TAIGA("minecraft:taiga"),
        OLD_GROWTH_PINE("minecraft:old_growth_pine_taiga"),
        OLD_GROWTH_SPRUCE("minecraft:old_growth_spruce_taiga"),
        SNOWY_TAIGA("minecraft:snowy_taiga"),
        SNOWY_PLAINS("minecraft:snowy_plains"),
        ICE_SPIKES("minecraft:ice_spikes"),
        GROVE("minecraft:grove"),
        SNOWY_SLOPES("minecraft:snowy_slopes"),
        FROZEN_PEAKS("minecraft:frozen_peaks"),
        JAGGED_PEAKS("minecraft:jagged_peaks"),
        STONY_PEAKS("minecraft:stony_peaks"),
        WINDSWEPT_HILLS("minecraft:windswept_hills"),
        WINDSWEPT_GRAVELLY("minecraft:windswept_gravelly_hills"),
        WINDSWEPT_FOREST("minecraft:windswept_forest"),
        SAVANNA("minecraft:savanna"),
        SAVANNA_PLATEAU("minecraft:savanna_plateau"),
        WINDSWEPT_SAVANNA("minecraft:windswept_savanna"),
        DESERT("minecraft:desert"),
        BADLANDS("minecraft:badlands"),
        WOODED_BADLANDS("minecraft:wooded_badlands"),
        ERODED_BADLANDS("minecraft:eroded_badlands"),
        JUNGLE("minecraft:jungle"),
        SPARSE_JUNGLE("minecraft:sparse_jungle"),
        BAMBOO_JUNGLE("minecraft:bamboo_jungle"),
        RIVERWOOD("ranges:riverwood");

        public final String id;

        B(String id) {
            this.id = id;
        }
    }

    private static final B[] BS = B.values();

    /** Every biome the palette names, in code order. Each ranges: one needs a biome definition of its own. */
    public static final String[] NAMES = Arrays.stream(BS).map(b -> b.id).toArray(String[]::new);

    /** Each palette biome's temperature code. */
    public static float code(int b) {
        return CODE_FLOOR + CODE_STEP * ((float) b + 1.0f);
    }

    /** The biomes and their codes, for the biome source (terrain.rs {@code own_biomes}), in code order. */
    public static Map<String, Float> biomes() {
        Map<String, Float> m = new java.util.LinkedHashMap<>();
        for (int i = 0; i < NAMES.length; i++) m.put(NAMES[i], code(i));
        return m;
    }

    /** Vanilla's temperature bands: frozen, cold, temperate, warm, hot. */
    static final float[] BANDS = {-0.45f, -0.15f, 0.2f, 0.55f};
    /** The map's lapse: one unit of temperature per this many blocks of height (read at the tier's height). */
    static final float LAPSE = 230.0f;
    /** Shores: within this many blocks of the sea and at most this high over it. */
    static final float SHORE0 = 10.0f, SHORE1 = 5.0f;
    /** A stream's valley floor (blocks from the edge; the map's slope under this; the tier under this). */
    static final float FLOOR0 = 28.0f, FLOOR1 = 0.22f, FLOOR2 = 110.0f;
    /** Upland and summit tiers (blocks over the sea), by temperature family (cold, temperate, warm). */
    static final float[] UPLAND = {70.0f, 95.0f, 110.0f};
    static final float[] SUMMIT = {150.0f, 175.0f, 190.0f};
    private static final int[] FAMILY = {0, 0, 1, 2, 2};
    /** Wooded rather than open: the map's slope over this (or shaded ground). */
    static final float WOODED = 0.16f;
    /** Steep enough for jagged peaks and stony shores (the final ground, rise over run). */
    static final float CRAG = 1.1f;

    /** The column's temperature class 0..4 (frozen, cold, temperate, warm, hot), read at its tier's height. */
    public static int klass(Column c) {
        float t = c.temperature + (c.ground - SEA - c.tier) / LAPSE;
        int n = 0;
        for (float b : BANDS) if (t >= b) n++;
        return n;
    }

    /** Arid land: hot and dry, or the hottest, driest of the warm (ARID), with a dry fringe about it. */
    static final float ARID0 = 0.36f, ARID1 = -0.06f;
    static final float ARID_FRINGE = 0.08f, FRINGE_GAIN = 4.5f, FRINGE_WIDE = 3.0f;
    static final double FRINGE_PERIOD = 420.0;
    /** Badlands from this tier in the arid country, or this steep; desert below. */
    static final float ARID_HILL = 70.0f;
    static final float ARID_HILL_WOBBLE0 = 26.0f, ARID_HILL_WOBBLE1 = 14.0f;
    static final double HILL_PERIOD0 = 260.0, HILL_PERIOD1 = 70.0;
    static final float ARID_STEEP = 0.32f;
    /** Both steepness tests wander by this much at STEEP_PERIOD. */
    static final float STEEP_WOBBLE = 0.20f;
    static final double STEEP_PERIOD = 90.0;
    static final double MESA_WARP = 320.0;

    /** Within the arid country, the mesa country: badlands down to the streams, their banks too. */
    static boolean mesaCountry(World world, int x, int z) {
        double fx = x, fz = z;
        long s = world.seed();
        double wx = fx + MESA_WARP * Ops.fbm(s ^ 0xB112L, fx, fz, 900.0, 3);
        double wz = fz + MESA_WARP * Ops.fbm(s ^ 0xB113L, fx, fz, 900.0, 3);
        return Ops.fbm(s ^ 0xB110L, wx, wz, 1400.0, 2) + 0.16 * Ops.fbm(s ^ 0xB114L, fx, fz, 260.0, 3)
                + 0.07 * Ops.fbm(s ^ 0xB116L, fx, fz, 90.0, 2) > 0.12;
    }

    public static boolean arid(Column c) {
        return aridity(c) >= 0.0f;
    }

    /** How far into the arid country a column lies, by its climate: 0 at the edge, negative outside it. */
    public static float aridity(Column c) {
        // (a tropical island is never the arid country's)
        if (c.isle) return -1.0f;
        float t = c.dryT + (c.ground - SEA - c.tier) / LAPSE;
        float h = c.dryH;
        return Math.max(Math.min(-h, t - BANDS[3]), Math.min(ARID1 - h, t - ARID0));
    }

    /** How far out the dry fringe reaches at x z, by aridity. */
    public static float fringeReach(long seed, int x, int z) {
        float n = (float) Ops.fbm(seed ^ 0xF41DL, x, z, FRINGE_PERIOD, 3);
        return ARID_FRINGE * clampF(1.0f + FRINGE_GAIN * n, 0.0f, FRINGE_WIDE);
    }

    static float steepWobble(long seed, int x, int z) {
        return STEEP_WOBBLE * (float) Ops.fbm(seed ^ 0xB117L, x, z, STEEP_PERIOD, 3);
    }

    static float aridHill(long seed, int x, int z) {
        double fx = x, fz = z;
        return ARID_HILL + ARID_HILL_WOBBLE0 * (float) Ops.fbm(seed ^ 0xB111L, fx, fz, HILL_PERIOD0, 3)
                + ARID_HILL_WOBBLE1 * (float) Ops.fbm(seed ^ 0xB115L, fx, fz, HILL_PERIOD1, 2);
    }

    /** Whether a column's climate puts it in the dry fringe (not arid, within its reach), for the scans. */
    public static boolean inFringe(World world, int x, int z, Column c) {
        float a = aridity(c);
        return a < 0.0f && a >= -fringeReach(world.seed(), x, z);
    }

    private static B dryFringe(Site s, Column c, float hill, float steep) {
        if (c.tier >= hill || c.slope > 0.22f + steep) return s.sp > 0.25f ? B.WOODED_BADLANDS : B.BADLANDS;
        if (c.tier >= 28.0f && c.slope < 0.12f) return B.SAVANNA_PLATEAU;
        if (s.v > -0.25f) return B.WINDSWEPT_SAVANNA;
        return B.SAVANNA;
    }

    /** What the palette knows of a column (one scratch per thread: no allocation per column). */
    private static final class Site {
        int klass;
        boolean wet;
        float humidity, above, slope;
        boolean crag, sunny, shaded, exposed;
        float v, sp;
        boolean snowbound;
        boolean busy;
    }

    private static final ThreadLocal<Site> SITE = ThreadLocal.withInitial(Site::new);

    /** How far under the snow line a cherry grove keeps, and the lowest tier it comes down to. */
    static final double CHERRY_SNOW = 12.0;
    static final float CHERRY_LOW = 55.0f;

    private static boolean cherry(Site s) {
        return s.klass == 2 && s.sunny && s.sp > 0.25f && !s.snowbound;
    }

    /** The surface biome Ranges chooses at block x z (an index into NAMES), or -1 (the sea's, vanilla's). */
    public static int surface(World world, int x, int z, Column c) {
        // (the sea's floor, under its water; a block flush with the water on the sea's side is the shore's)
        if (c.ground < SEA - 1.0f && c.toSea <= 0.0f) return -1;
        // a mushroom island's land: mushroom fields all over, to its rim
        if (c.mushroom && c.ground >= SEA) return B.MUSHROOM_FIELDS.ordinal();
        Site site = SITE.get();
        if (site.busy) site = new Site();
        site.busy = true;
        try {
            return surfaceAt(world, x, z, c, site).ordinal();
        } finally {
            site.busy = false;
        }
    }

    private static B surfaceAt(World world, int x, int z, Column c, Site site) {
        float above = c.ground - SEA;
        int klass = klass(c);
        long s = world.seed();
        double fx = x, fz = z;
        float sin = (float) Math.sin(c.aspect), cos = (float) Math.cos(c.aspect);
        site.klass = klass;
        site.wet = c.humidity >= 0.0f;
        site.humidity = c.humidity;
        site.above = above;
        site.slope = c.slope;
        site.crag = groundSlopeWide(world, x, z) >= CRAG;
        site.sunny = c.slope > 0.06f && sin > 0.5f;
        site.shaded = c.slope > 0.06f && sin < -0.5f;
        site.exposed = (c.toSea < 260.0f && c.slope > 0.06f && cos < -0.5f) || (c.tier > 120.0f && c.slope > 0.35f);
        site.v = (float) Ops.fbm(s ^ 0xB10EL, fx, fz, 500.0, 2);
        site.sp = (float) Ops.fbm(s ^ 0xB10FL, fx, fz, 900.0, 2);
        site.snowbound = (double) c.ground > Surface.snowLine(c.temperature) - CHERRY_SNOW;
        boolean stream = c.toWater < c.toSea - 1.0f;
        if (above < SHORE1 && c.toSea < SHORE0) return shore(site, world, x, z, c);
        if (c.water > DRY && wideWater(world, x, z)) return site.klass == 0 ? B.FROZEN_RIVER : B.RIVER;
        if (arid(c)) {
            // the arid country, one place: desert on the low ground, badlands on its hills and mesas
            float hill = aridHill(s, x, z);
            float steep = steepWobble(s, x, z);
            if (c.tier >= SUMMIT[2] || (site.crag && c.tier >= hill)) return B.ERODED_BADLANDS;
            if (c.tier >= hill || c.slope > ARID_STEEP + steep || mesaCountry(world, x, z))
                return site.sp > 0.25f ? B.WOODED_BADLANDS : B.BADLANDS;
            return B.DESERT;
        }
        if (aridity(c) >= -fringeReach(s, x, z)) return dryFringe(site, c, aridHill(s, x, z), steepWobble(s, x, z));
        if (c.tier < UPLAND[FAMILY[site.klass]] && gorge(world, x, z, c)) {
            // a gorge: its floor and walls take the country's woods and stony uplands, not the open lowland's
            return c.slope > GORGE2 ? upland(site) : woodland(site);
        }
        if (stream && c.toWater <= FLOOR0 && c.slope < FLOOR1 && c.tier < FLOOR2) return valley(site);
        int family = FAMILY[site.klass];
        if (c.tier >= SUMMIT[family]) return summit(site);
        if (c.tier >= UPLAND[family]) return upland(site);
        if (c.tier >= CHERRY_LOW && cherry(site)) return B.CHERRY_GROVE;
        if (site.slope > WOODED || site.shaded) return woodland(site);
        return lowland(site);
    }

    /** The cold coasts: over the variant noise past COLD_SHORE0, on gentle ground, the spruce wood comes down to the
     * shore; over the special noise past COLD_SHORE1, a snowy beach. */
    static final float COLD_SHORE0 = 0.2f, COLD_SHORE1 = 0.3f, COLD_SHORE2 = 0.2f;

    /** Whether a cold shore column is one where the spruce come down to the water. */
    public static boolean spruceShore(World world, int x, int z, Column c) {
        return klass(c) == 1 && c.slope < COLD_SHORE2
                && (float) Ops.fbm(world.seed() ^ 0xB10EL, x, z, 500.0, 2) > COLD_SHORE0;
    }

    private static B shore(Site s, World world, int x, int z, Column c) {
        if (s.crag || (s.exposed && s.slope > 0.15f)) return B.STONY_SHORE;
        switch (s.klass) {
            case 0:
                return B.SNOWY_BEACH;
            case 1:
                if (s.v > COLD_SHORE0 && c.slope < COLD_SHORE2) return s.sp < -0.3f ? B.SNOWY_TAIGA : B.TAIGA;
                if (s.sp > COLD_SHORE1) return B.SNOWY_BEACH;
                return B.BEACH;
            case 3:
            case 4:
                if (s.wet && s.sp > -0.1f && c.slope < 0.1f) return B.MANGROVE_SWAMP;
                return B.BEACH;
            case 2:
                if (s.wet && islet(world, x, z, c, s)) return B.MUSHROOM_FIELDS;
                return B.BEACH;
            default:
                return B.BEACH;
        }
    }

    /** A stream's valley floor. */
    private static B valley(Site s) {
        switch (s.klass) {
            case 0:
                return B.SNOWY_TAIGA;
            case 1:
                return s.wet ? B.OLD_GROWTH_SPRUCE : B.TAIGA;
            case 2:
                if (s.humidity > 0.3f && s.slope < 0.06f && s.above < 20.0f) return B.SWAMP;
                if (s.humidity > -0.35f) return B.RIVERWOOD;
                return B.PLAINS;
            case 3:
                if (!s.wet) return B.PLAINS;
                if (s.slope < 0.06f && s.above < 20.0f) return B.SWAMP;
                return B.SPARSE_JUNGLE;
            default:
                if (!s.wet) return B.SAVANNA;
                if (s.above < 12.0f) return B.MANGROVE_SWAMP;
                return B.JUNGLE;
        }
    }

    private static B lowland(Site s) {
        switch (s.klass) {
            case 0:
                if (!s.wet) return s.slope < 0.08f && s.sp > 0.3f ? B.ICE_SPIKES : B.SNOWY_PLAINS;
                return s.v > 0.25f ? B.SNOWY_PLAINS : B.SNOWY_TAIGA;
            case 1:
                if (!s.wet) return s.v > 0.2f ? B.OLD_GROWTH_PINE : B.TAIGA;
                return B.TAIGA;
            case 2:
                if (!s.wet) return s.v > 0.25f ? B.SUNFLOWER_PLAINS : B.PLAINS;
                return s.v > 0.25f ? B.FLOWER_FOREST : B.FOREST;
            case 3:
                if (!s.wet) return B.SAVANNA;
                return s.v > 0.2f ? B.PLAINS : B.SPARSE_JUNGLE;
            default:
                if (!s.wet) return B.SAVANNA;
                return s.v > 0.3f ? B.SPARSE_JUNGLE : B.JUNGLE;
        }
    }

    /** Slopes and shaded ground below the uplands. */
    private static B woodland(Site s) {
        switch (s.klass) {
            case 0:
                return B.SNOWY_TAIGA;
            case 1:
                return s.wet ? B.OLD_GROWTH_SPRUCE : B.OLD_GROWTH_PINE;
            case 2:
                if (!s.wet) return s.v > 0.3f ? B.OLD_GROWTH_BIRCH : B.BIRCH_FOREST;
                if (s.shaded && s.sp < -0.4f) return B.PALE_GARDEN;
                if (s.shaded) return B.DARK_FOREST;
                return s.v > 0.15f ? B.DAPPLED_FOREST : B.FOREST;
            case 3:
                if (!s.wet) return s.exposed ? B.WINDSWEPT_SAVANNA : B.SAVANNA;
                return s.sp > 0.35f ? B.BAMBOO_JUNGLE : B.JUNGLE;
            default:
                if (!s.wet) return s.v > 0.2f ? B.WOODED_BADLANDS : B.BADLANDS;
                return s.sp > 0.2f ? B.BAMBOO_JUNGLE : B.JUNGLE;
        }
    }

    private static B upland(Site s) {
        switch (s.klass) {
            case 0:
                return s.wet ? B.GROVE : B.SNOWY_SLOPES;
            case 1:
                if (s.sunny && s.slope < 0.25f) return B.MEADOW;
                return s.wet ? B.WINDSWEPT_FOREST : B.WINDSWEPT_GRAVELLY;
            case 2:
                if (cherry(s)) return B.CHERRY_GROVE;
                if (s.exposed) return B.WINDSWEPT_HILLS;
                if (!s.wet) return B.MEADOW;
                return s.v > 0.0f ? B.MEADOW : B.TAIGA;
            case 3:
                return s.wet ? B.FOREST : B.SAVANNA_PLATEAU;
            default:
                if (!s.wet) return s.slope > 0.35f ? B.ERODED_BADLANDS : B.WOODED_BADLANDS;
                return B.SPARSE_JUNGLE;
        }
    }

    private static B summit(Site s) {
        switch (s.klass) {
            case 0:
                return s.crag ? B.JAGGED_PEAKS : B.FROZEN_PEAKS;
            case 1:
                return s.crag ? B.JAGGED_PEAKS : B.SNOWY_SLOPES;
            case 4:
                if (!s.wet) return B.ERODED_BADLANDS;
                return B.STONY_PEAKS;
            default:
                return B.STONY_PEAKS;
        }
    }

    /** A gorge: the ground GORGE0 blocks off stands GORGE1 or more over this column's on three sides or four; and the
     * slope over which its walls count as walls. Under a wall: WALL over it twice as far off. */
    static final int GORGE0 = 48;
    static final float GORGE1 = 30.0f, GORGE2 = 0.6f;
    static final float WALL = 80.0f;
    private static final int[][] SIDES = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}};

    private static boolean over(World world, int x, int z, Column c, int dx, int dz, float by) {
        return world.cachedColumn(x + dx, z + dz).ground > c.ground + by;
    }

    static boolean gorge(World world, int x, int z, Column c) {
        int d = GORGE0;
        int n = 0;
        for (int[] s : SIDES) if (over(world, x, z, c, s[0] * d, s[1] * d, GORGE1)) n++;
        if (n >= 3) return true;
        for (int[] s : SIDES)
            if (over(world, x, z, c, s[0] * d, s[1] * d, GORGE1) && over(world, x, z, c, s[0] * 2 * d, s[1] * 2 * d, WALL))
                return true;
        return false;
    }

    /** Water across: the columns 4 blocks off on all four sides are water too (a river, not a small stream). */
    static boolean wideWater(World world, int x, int z) {
        return world.cachedColumn(x + 4, z).water > DRY && world.cachedColumn(x - 4, z).water > DRY
                && world.cachedColumn(x, z + 4).water > DRY && world.cachedColumn(x, z - 4).water > DRY;
    }

    /** A small island: land near the sea with the sea all round it, 90 blocks off in four directions. */
    private static boolean islet(World world, int x, int z, Column c, Site s) {
        if (c.toSea > 40.0f || s.sp < 0.2f) return false;
        return world.cachedColumn(x + 90, z).ground < SEA && world.cachedColumn(x - 90, z).ground < SEA
                && world.cachedColumn(x, z + 90).ground < SEA && world.cachedColumn(x, z - 90).ground < SEA;
    }

    /** Ranges' biome at this column and block y (an index into NAMES), or -1 for vanilla's choice. */
    public static int biome(World world, int x, int z, Column c, int y) {
        if ((float) y < c.ground - SURFACE_DEPTH) return -1;
        return surface(world, x, z, c);
    }

    /** What the map's temperature field reads at this column and y: the temperature, or the biome's code. */
    public static float temperatureField(World world, int x, int z, Column c, int y) {
        int b = biome(world, x, z, c, y);
        return b < 0 ? c.temperature : code(b);
    }

    /** The same, given the column's surface choice ({@link #surface}, -1 for none), for a whole column of y. */
    public static float fieldValue(Column c, int chosen, int y) {
        if (chosen >= 0 && (float) y >= c.ground - SURFACE_DEPTH) return code(chosen);
        return c.temperature;
    }

    /** The riverwood (kept for the features proof's tests): the temperate valley floor. */
    public static boolean riverwood(World world, int x, int z, Column c) {
        return surface(world, x, z, c) == B.RIVERWOOD.ordinal();
    }

    // ---- placed features' rules ------------------------------------------------------------------------------------

    /**
     * A placed feature's rule on the map (Rust's {@code enum Rule}): its kind, and for a tree, plant or rock its index
     * (into Trees.FORMS, Plants.PLANTS, ROCKS). Made once per feature ({@link #placement}); compare kinds with ==.
     */
    public record Rule(Kind kind, int index) {
        public enum Kind {
            /** Dry ground within STREAMSIDE blocks of a stream's edge (not the sea's). */
            STREAMSIDE,
            /** Ground at least STEEP steep (groundSlope). (No feature uses it now.) */
            STEEP,
            /** One of the tree library's forms: kept where treeChance says. */
            TREE,
            /** Vanilla's own trees (Trees.STOCK, as ranges:stock/NAME): only in the groves. */
            STOCK,
            /** One of the plant library's patches: kept where plantChance says. */
            PLANT,
            /** A boulder: kept in a boulder field, about a tor, an erratic's apron. */
            ROCK
        }

        public static final Rule STREAMSIDE_RULE = new Rule(Kind.STREAMSIDE, 0);
        public static final Rule STEEP_RULE = new Rule(Kind.STEEP, 0);
        public static final Rule STOCK_RULE = new Rule(Kind.STOCK, 0);

        public static Rule tree(int i) {
            return TREE_RULES[i];
        }

        public static Rule plant(int i) {
            return PLANT_RULES[i];
        }

        public static Rule rock(int i) {
            return ROCK_RULES[i];
        }

        private static final Rule[] TREE_RULES = make(Kind.TREE, Trees.FORMS.length);
        private static final Rule[] PLANT_RULES = make(Kind.PLANT, Plants.PLANTS.length);
        private static final Rule[] ROCK_RULES = make(Kind.ROCK, 3);

        private static Rule[] make(Kind k, int n) {
            Rule[] r = new Rule[n];
            for (int i = 0; i < n; i++) r[i] = new Rule(k, i);
            return r;
        }
    }

    /** The landforms' boulders (ranges:rock/NAME): plain, mossy (in the wet), andesite. */
    public static final String[] ROCKS = {"ranges:rock/boulder", "ranges:rock/mossy_boulder", "ranges:rock/stone_boulder"};
    public static final float STREAMSIDE = 5.0f;
    public static final float STEEP = 1.0f;

    /** The rule of a Ranges placed feature, by its name; null for a feature with no rule of Ranges' own. */
    public static Rule placement(String name) {
        if (name.startsWith("ranges:stock/")) return Rule.STOCK_RULE;
        if (name.startsWith("ranges:tree/")) {
            Integer i = FORM_INDEX.get(name);
            return i == null ? null : Rule.tree(i);
        }
        if (name.startsWith("ranges:plant/")) {
            for (int i = 0; i < Plants.PLANTS.length; i++) if (Plants.PLANTS[i].name().equals(name)) return Rule.plant(i);
            return null;
        }
        if (name.startsWith("ranges:rock/")) {
            for (int i = 0; i < ROCKS.length; i++) if (ROCKS[i].equals(name)) return Rule.rock(i);
            return null;
        }
        return null;
    }

    private static final double[] BARE_CODES = {3.0, 4.0, 7.0, 15.0, Surface.COBBLESTONE, Surface.MOSSY_COBBLESTONE};
    private static final int[][] SHORE_NEAR = {{3, 0}, {-3, 0}, {0, 3}, {0, -3}, {2, 2}, {-2, 2}, {2, -2}, {-2, -2}};

    private static boolean bare(World world, int x, int z) {
        Column q = world.cachedColumn(x, z);
        if (!(q.water <= DRY && q.ground < 72.0f)) return false;
        double cover = Surface.landCover(world, x, z);
        for (double b : BARE_CODES) if (cover == b) return true;
        // (or a shore's biome whatever its cover: a spruce had stood on a stony shore's outcrop)
        int b = surface(world, x, z, q);
        return b == B.BEACH.ordinal() || b == B.SNOWY_BEACH.ordinal() || b == B.STONY_SHORE.ordinal();
    }

    /** Whether x z is a shore's low bare ground by the sea (sand, red sand, shingle, a rock shelf, cobbles), or
     * beside it: only palms stand there. */
    public static boolean shoreGround(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        if (c.toSea > 40.0f || c.ground >= 72.0f || c.water > DRY) return false;
        if (bare(world, x, z)) return true;
        for (int[] d : SHORE_NEAR) if (bare(world, x + d[0], z + d[1])) return true;
        return false;
    }

    /** Whether the rule holds at block x z. */
    public static boolean allows(Rule rule, World world, int x, int z) {
        Rule.Kind k = rule.kind();
        boolean grows = k == Rule.Kind.TREE || k == Rule.Kind.STOCK || k == Rule.Kind.PLANT || k == Rule.Kind.ROCK;
        if (grows && onCone(world, x, z)) return false;
        // (and no tree on a horn's or pyramid's raised summit)
        if ((k == Rule.Kind.TREE || k == Rule.Kind.STOCK) && world.cachedColumn(x, z).peak == 1) return false;
        switch (k) {
            case STREAMSIDE: {
                Column c = world.cachedColumn(x, z);
                return c.water <= DRY && c.toWater > 0.0f && c.toWater <= STREAMSIDE && nearStream(world, x, z, c.toWater);
            }
            case STEEP:
                return groundSlope(world, x, z) >= STEEP;
            case TREE: {
                int i = rule.index();
                Trees.Kind kind = Trees.FORMS[i].kind();
                // (a palm may stand there)
                if (kind != Trees.Kind.PALM && shoreGround(world, x, z)) return false;
                if (kind == Trees.Kind.LANDMARK) return landmarkAllows(world, i, x, z);
                float p = treeChance(i, stand(world, x, z));
                return p > 0.0f && unit(world.seed(), x, z, (long) i + 1) < p;
            }
            case STOCK:
                if (shoreGround(world, x, z)) return false;
                return unit(world.seed(), x, z, 0) < stockChance(stand(world, x, z));
            case PLANT: {
                int i = rule.index();
                float p = plantChance(world, i, x, z);
                return p > 0.0f && unit(world.seed(), x, z, 0x9A00L + i) < p;
            }
            case ROCK: {
                double[] m = world.mapPoint(x, z);
                float p = Landform.scatter(world, m[0], m[1]);
                if (p <= 0.0f || unit(world.seed(), x, z, 0x20C0L + rule.index()) >= p) return false;
                // the kind by the place: mossy in the wet, andesite in the dry and the cold, plain cobble otherwise
                Column c = world.cachedColumn(x, z);
                int want = c.humidity > 0.15f && c.temperature > -0.3f ? 1
                        : c.humidity < -0.2f || c.temperature < -0.3f ? 2 : 0;
                return rule.index() == want;
            }
            default:
                return false;
        }
    }

    /** Whether x z lies on a volcano's bare cone: no tree, plant or boulder there. */
    public static boolean onCone(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        return c.peak == 2 && c.volcano.t() < 0.8f;
    }

    // ---- stands (stage 3, docs/trees.md) ---------------------------------------------------------------------------
    //
    // Every tree Ranges places is a candidate (a placed feature's count) kept or dropped here, by what the land is like
    // where it would stand: the grove field makes woods in clumps with edges and glades; old growth in sheltered low
    // ground inside the groves; streamside forms follow the streams; wind-cut forms the exposed coasts and ridges;
    // krummholz thins up the treeline; lone specimens stand in the open; now and then a burnt patch holds only dead
    // wood. Vanilla's own trees for the biome stay too, but only in the groves (stockChance).

    /** What the stands know of a place. Immutable; shared from the per-thread cache. */
    public static final class Stand {
        /** The palette's biome (an index into NAMES), or -1. */
        public final int biome;
        /** 0..1: in a grove; on a grove's outer edge; old growth; by a stream; exposed; on a hilltop; the treeline. */
        public final float grove, edge, old, wet, exposed, ridge, alpine;
        /** Warm (class warm or hot); cold (cold or frozen); stony ground or steep; in a burnt patch. */
        public final boolean warm, cold, stony, burnt;
        /** 0..1: which of the biome's secondary woods grow here; on the coast proper. */
        public final float patch, sea;
        /** Well above the snow line (snowfield ground, where no species roots). */
        public final boolean snowy;

        public static final Stand NONE = new Stand(-1, 0f, 0f, 0f, 0f, 0f, 0f, 0f, false, false, false, false, 0f, 0f, false);

        public Stand(int biome, float grove, float edge, float old, float wet, float exposed, float ridge, float alpine,
                boolean warm, boolean cold, boolean stony, boolean burnt, float patch, float sea, boolean snowy) {
            this.biome = biome;
            this.grove = grove;
            this.edge = edge;
            this.old = old;
            this.wet = wet;
            this.exposed = exposed;
            this.ridge = ridge;
            this.alpine = alpine;
            this.warm = warm;
            this.cold = cold;
            this.stony = stony;
            this.burnt = burnt;
            this.patch = patch;
            this.sea = sea;
            this.snowy = snowy;
        }
    }

    /** The grove field's threshold and the width of a grove's edge band below it. */
    static final float GROVE_AT = 0.2f, GROVE_SOFT = 0.03f, EDGE_BAND = 0.1f;
    /** A dense wood's grove bias, and its own trees in the grove this many times as many. */
    static final float DENSE = 0.3f, DENSE_TREES = 1.6f;
    /** The grove noise's scale (blocks), and the glades'. */
    static final double GROVE_SCALE = 48.0, GLADE_SCALE = 24.0;
    /** Shelter: the ground against the mean of a ring this far about. */
    static final float RING = 28.0f;
    private static final float TAU = 6.2831855f;

    /** A uniform 0..1 from a world seed, a block and a salt. */
    static float unit(long seed, int x, int z, long salt) {
        return (float) (Ops.mix(seed ^ 0x7EE57EE5L, x, z, salt) >>> 40) / (float) (1L << 24);
    }

    static float smooth(float a, float b, float v) {
        float t = clampF((v - a) / (b - a), 0.0f, 1.0f);
        return t * t * (3.0f - 2.0f * t);
    }

    static float clampF(float v, float lo, float hi) {
        return v < lo ? lo : (v > hi ? hi : v);
    }

    /** Each palette biome's grove bias (-1 for a biome the library doesn't name, as Rust's unwrap_or(-1.0)). */
    private static final float[] BIAS = new float[NAMES.length];
    /** Each palette biome's weight for each form. */
    private static final float[][] WEIGHTS = new float[NAMES.length][Trees.FORMS.length];
    /** Each palette biome's main wood (an index into Trees.WOODS), or -1. */
    private static final int[] MAIN_WOOD = new int[NAMES.length];
    /** A form's index by its placed feature's name. */
    private static final Map<String, Integer> FORM_INDEX = new HashMap<>();
    /** Each form's landmark (an index into Trees.LANDMARKS), or -1; and its expected trees a chunk. */
    private static final int[] LANDMARK_OF = new int[Trees.FORMS.length];
    private static final float[] LANDMARK_DENSITY = new float[Trees.FORMS.length];
    private static final boolean[] SPRUCE = new boolean[Trees.WOODS.length], ACACIA = new boolean[Trees.WOODS.length];
    /** Each palette biome's weight for each plant. */
    private static final float[][] PLANT_WEIGHTS = new float[NAMES.length][Plants.PLANTS.length];

    static {
        Arrays.fill(BIAS, -1.0f);
        for (Trees.Biome tb : Trees.BIOMES) {
            int i = indexOf(NAMES, tb.name());
            if (i < 0) continue;
            BIAS[i] = tb.bias();
            for (int k = 0; k < tb.forms().length; k++) WEIGHTS[i][tb.forms()[k]] = tb.weights()[k];
        }
        for (int b = 0; b < NAMES.length; b++) {
            float[] by = new float[Trees.WOODS.length];
            for (int i = 0; i < Trees.FORMS.length; i++)
                // (a species is a landmark, not the biome's wood)
                if (Trees.FORMS[i].kind() != Trees.Kind.LANDMARK) by[Trees.FORMS[i].wood()] += WEIGHTS[b][i];
            // (Rust's max_by keeps the last of equal maxima)
            int best = 0;
            for (int w = 1; w < by.length; w++) if (Float.compare(by[w], by[best]) >= 0) best = w;
            MAIN_WOOD[b] = by[best] > 0.0f ? best : -1;
        }
        for (int i = 0; i < Trees.FORMS.length; i++) FORM_INDEX.putIfAbsent(Trees.FORMS[i].name(), i);
        Arrays.fill(LANDMARK_OF, -1);
        for (int k = 0; k < Trees.LANDMARKS.length; k++)
            if (LANDMARK_OF[Trees.LANDMARKS[k].form()] < 0) LANDMARK_OF[Trees.LANDMARKS[k].form()] = k;
        for (int i = 0; i < Trees.FORMS.length; i++) LANDMARK_DENSITY[i] = density(i);
        for (int w = 0; w < Trees.WOODS.length; w++) {
            SPRUCE[w] = Trees.WOODS[w].equals("spruce");
            ACACIA[w] = Trees.WOODS[w].equals("acacia");
        }
        for (Plants.Biome pb : Plants.BIOMES) {
            int i = indexOf(NAMES, pb.name());
            if (i < 0) continue;
            for (int k = 0; k < pb.plants().length; k++) PLANT_WEIGHTS[i][pb.plants()[k]] = pb.weights()[k];
        }
    }

    private static int indexOf(String[] a, String s) {
        for (int i = 0; i < a.length; i++) if (a[i].equals(s)) return i;
        return -1;
    }

    /** How much of a biome's secondary wood grows at a stand: each secondary wood has its own band of the patch field. */
    static float secondary(int wood, float patch) {
        float centre = fract((float) wood * 0.618034f);
        float d = Math.abs(patch - centre);
        d = Math.min(d, 1.0f - d);
        return 1.0f - smooth(SECONDARY0, SECONDARY1, d);
    }

    private static float fract(float v) {
        return v - (float) (long) v;
    }

    /** A secondary wood's band of the patch field, and the old growth's share over which every wood grows in it. */
    static final float SECONDARY0 = 0.05f, SECONDARY1 = 0.1f, MIXED_OLD0 = 0.6f, MIXED_OLD1 = 0.9f;
    /** Spruce's mature and tall forms kept at this share; acacia's giants this many times as often. */
    static final float SPRUCE_TALL = 0.55f, ACACIA_GIANT = 3.0f;

    /** The grove field at x z before the biome's bias and the land's (about -0.6..0.6). */
    static float groveNoise(long seed, int x, int z) {
        double fx = x, fz = z;
        // (a slow field sets each region's grove size, from small copses to broad woods)
        float w = smooth(-0.3f, 0.3f, (float) Ops.fbm(seed ^ 0x6A12L, fx, fz, 700.0, 1));
        float small = (float) Ops.fbm(seed ^ 0x6A0EL, fx, fz, GROVE_SCALE * 0.6, 3);
        float broad = (float) Ops.fbm(seed ^ 0x6A13L, fx, fz, GROVE_SCALE * 1.8, 3);
        float a = 1.0f - w;
        float n = (a * small + w * broad) / (float) Math.sqrt(a * a + w * w);
        float glade = (float) Ops.fbm(seed ^ 0x6A0FL, fx, fz, GLADE_SCALE, 2);
        return n + 0.12f * Math.min(glade, 0.0f);
    }

    /** A long-keyed per-thread memo (open addressing), cleared when it grows past its limit (as the Rust's maps). */
    static final class CellMemo<T> {
        private final int limit;
        private long seed;
        private long[] keys = new long[1 << 12];
        private Object[] values = new Object[1 << 12];
        private int size;

        CellMemo(int limit) {
            this.limit = limit;
        }

        @SuppressWarnings("unchecked")
        T get(long seed, long key) {
            if (seed != this.seed) return null;
            int mask = keys.length - 1;
            for (int i = slot(key, mask);; i = (i + 1) & mask) {
                Object v = values[i];
                if (v == null) return null;
                if (keys[i] == key) return (T) v;
            }
        }

        void put(long seed, long key, T value) {
            if (seed != this.seed || size > limit) {
                this.seed = seed;
                Arrays.fill(values, null);
                size = 0;
            }
            if (2 * (size + 1) > keys.length) grow();
            insert(key, value);
        }

        private void insert(long key, Object value) {
            int mask = keys.length - 1;
            for (int i = slot(key, mask);; i = (i + 1) & mask) {
                if (values[i] == null) {
                    keys[i] = key;
                    values[i] = value;
                    size++;
                    return;
                }
                if (keys[i] == key) {
                    values[i] = value;
                    return;
                }
            }
        }

        private static int slot(long key, int mask) {
            return (int) ((key * 0x9E3779B97F4A7C15L) >>> 40) & mask;
        }

        private void grow() {
            long[] k = keys;
            Object[] v = values;
            keys = new long[k.length * 2];
            values = new Object[v.length * 2];
            size = 0;
            for (int i = 0; i < k.length; i++) if (v[i] != null) insert(k[i], v[i]);
        }

        void clear() {
            Arrays.fill(values, null);
            size = 0;
        }
    }

    private static final ThreadLocal<CellMemo<Stand>> STANDS = ThreadLocal.withInitial(() -> new CellMemo<>(200_000));

    private static long cellKey(int x, int z) {
        return ((long) Math.floorDiv(x, 4) << 32) | (Math.floorDiv(z, 4) & 0xFFFFFFFFL);
    }

    /** What the stands know of block x z: one stand per 4-block cell, read at its centre, kept per thread. */
    public static Stand stand(World world, int x, int z) {
        CellMemo<Stand> memo = STANDS.get();
        long key = cellKey(x, z);
        Stand s = memo.get(world.seed(), key);
        if (s != null) return s;
        s = standAt(world, Math.floorDiv(x, 4) * 4 + 2, Math.floorDiv(z, 4) * 4 + 2);
        memo.put(world.seed(), key, s);
        return s;
    }

    /** Forgets this thread's stands and plant sites (for checks that read one seed through different maps). */
    public static void forgetCaches() {
        STANDS.get().clear();
        SITES.get().clear();
    }

    private static Stand standAt(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        int biome = surface(world, x, z, c);
        if (biome < 0) return Stand.NONE;
        if (c.water > DRY) return new Stand(biome, 0f, 0f, 0f, 0f, 0f, 0f, 0f, false, false, false, false, 0f, 0f, false);
        long seed = world.seed();
        float g = c.ground;
        // shelter: the ground against a ring about it
        float sum = 0.0f;
        for (int k = 0; k < 8; k++) {
            float a = (float) k * TAU / 8.0f;
            sum += world.cachedColumn(x + (int) (RING * (float) Math.cos(a)), z + (int) (RING * (float) Math.sin(a))).ground;
        }
        float ring = sum / 8.0f;
        float hollow = smooth(0.0f, 8.0f, ring - g);
        float ridge = smooth(2.0f, 12.0f, g - ring);
        boolean stream = c.toWater < c.toSea - 1.0f;
        float wet = stream ? 1.0f - smooth(2.0f, 14.0f, c.toWater) : 0.0f;
        float slope = groundSlope(world, x, z);
        float coast = 1.0f - smooth(10.0f, 50.0f, c.toSea);
        float sea = (1.0f - smooth(60.0f, 110.0f, c.toSea)) * (1.0f - smooth(105.0f, 120.0f, g));
        // (the line wobbles about 6 either way, and a grove lifts the snow off its own ground: well over it, then)
        boolean snowy = (double) g > Surface.snowLine(c.temperature) + 8.0;
        float high = smooth(110.0f, 170.0f, c.tier);
        float exposed = Math.max(Math.max(ridge, coast * smooth(0.0f, 0.2f, c.slope + 0.1f)), high * smooth(0.2f, 0.5f, slope));
        double cover = Surface.landCover(world, x, z);
        // (a dense wood, the jungle and the dark woods, holds on steep ground too: only rock stops it)
        boolean dense = BIAS[biome] >= DENSE;
        boolean stony = Surface.stony(cover) || (!dense && (double) slope >= Surface.STEEP);
        float raw = groveNoise(seed, x, z) + BIAS[biome] + 0.25f * wet + 0.12f * hollow - 0.2f * exposed
                - 0.25f * smooth(0.5f, 1.0f, slope);
        float grove = stony ? 0.0f : smooth(GROVE_AT - GROVE_SOFT, GROVE_AT + GROVE_SOFT, raw);
        float edge = grove > 0.5f ? 0.0f : smooth(GROVE_AT - EDGE_BAND, GROVE_AT - GROVE_SOFT, raw);
        float old = grove * smooth(0.2f, 0.7f, Math.max(hollow, wet * 0.8f)) * (1.0f - smooth(0.4f, 0.8f, slope))
                * (1.0f - high);
        float alpine = smooth(50.0f, 90.0f, c.tier) * (1.0f - smooth(150.0f, 230.0f, c.tier));
        boolean burnt = Ops.fbm(seed ^ 0x6A10L, x, z, 260.0, 2) > 0.5;
        float patch = clampF(0.5f + (float) Ops.fbm(seed ^ 0x6A11L, x, z, 90.0, 2), 0.0f, 1.0f);
        int klass = klass(c);
        return new Stand(biome, grove, edge, old, wet, exposed, ridge, alpine, klass >= 3, klass <= 1, stony, burnt,
                patch, sea, snowy);
    }

    /** The share of vanilla's own tree candidates kept at a stand: all of them in a grove, none outside. */
    public static float stockChance(Stand s) {
        return s.burnt || s.stony ? 0.0f : s.grove;
    }

    /** The jungle's wood (an index into Trees.WOODS), and the Monterey cypress (no cold coast's tree). */
    static final int JUNGLE = 5;
    static final String MONTEREY = "ranges:tree/spruce/monterey_cypress";

    /** The share of form i's candidates kept at a stand: its kind's chance there times the biome's weight for it. */
    public static float treeChance(int i, Stand s) {
        int b = s.biome;
        if (b < 0) return 0.0f;
        float w = WEIGHTS[b][i];
        if (w <= 0.0f) return 0.0f;
        float open = 1.0f - s.grove, g = s.grove;
        Trees.Form form = Trees.FORMS[i];
        Trees.Kind kind = form.kind();
        // a beach: a warm one's trees are its palms alone; and no jungle wood on a cooler one
        if (b == B.BEACH.ordinal() && (s.warm || form.wood() == JUNGLE)) return 0.0f;
        // the Monterey cypress, a mild coast's tree: none on a cold or snowy one
        if (s.cold && form.name().equals(MONTEREY)) return 0.0f;
        int lm = LANDMARK_OF[i];
        boolean hardy = kind == Trees.Kind.LANDMARK && lm >= 0 && Trees.LANDMARKS[lm].habitat() >= 4;
        if (s.stony && !hardy && kind != Trees.Kind.SHRUB && kind != Trees.Kind.KRUMMHOLZ && kind != Trees.Kind.WINDSWEPT)
            return 0.0f;
        float dead = s.burnt ? 1.0f : 0.0f;
        float live = 1.0f - dead;
        float p;
        switch (kind) {
            case MATURE -> p = live * (0.3f * g + open * (0.012f + 0.05f * s.ridge));
            case YOUNG -> p = live * (0.12f * g + 0.4f * s.edge + 0.03f * open);
            case SHRUB -> p = live * (0.4f * s.edge + 0.1f * open);
            case THICKET -> p = live * 0.3f * s.edge;
            case BROKEN -> p = live * (0.04f * g + 0.06f * s.exposed * open);
            case GIANT -> p = live * (0.35f * s.old + 0.015f * open * s.ridge);
            case TALLPINE -> p = live * 0.2f * g;
            case SNAG -> p = 0.05f * g + 0.3f * s.old + 0.1f * s.wet + 0.35f * dead;
            case FALLEN -> p = 0.12f * g + 0.4f * s.old + 0.15f * s.wet + 0.02f * open + 0.3f * dead;
            case STUMP -> p = 0.08f * g + 0.1f * s.edge + 0.12f * s.old + 0.01f * open + 0.3f * dead;
            case WINDSWEPT -> p = live * 0.35f * s.exposed * (1.0f - 0.5f * g);
            case KRUMMHOLZ -> p = live * 0.4f * s.alpine * (1.0f - 0.5f * g);
            case STREAMSIDE -> p = live * 0.5f * s.wet;
            case SWAMP -> p = live * (0.25f * g + 0.3f * s.wet);
            case PALM -> p = s.warm ? live * 0.3f : 0.0f;
            case MUSHROOM -> p = live * (0.12f * s.old + 0.015f * g);
            case LANDMARK -> {
                // a species: its habitat's share, times its expected trees a chunk
                if (lm < 0) return 0.0f;
                // (no species on snowfield ground)
                if (s.snowy) return 0.0f;
                float fit = switch (Trees.LANDMARKS[lm].habitat()) {
                    case 0 -> open;
                    case 1 -> g;
                    case 2 -> Math.min(s.old + 0.25f * g, 1.0f);
                    case 3 -> 0.35f + 0.65f * s.wet;
                    // (exposed coast: the sea cliffs and headlands, not inland ridges)
                    case 4 -> s.sea * (0.25f + 0.75f * s.exposed);
                    default -> 1.0f;
                };
                p = live * fit * LANDMARK_DENSITY[i];
            }
            default -> p = 0.0f;
        }
        int wood = form.wood();
        float mix = kind == Trees.Kind.MUSHROOM || kind == Trees.Kind.LANDMARK || MAIN_WOOD[b] == wood ? 1.0f
                : Math.max(secondary(wood, s.patch), smooth(MIXED_OLD0, MIXED_OLD1, s.old));
        float dense = BIAS[b] >= DENSE && (kind == Trees.Kind.YOUNG || kind == Trees.Kind.MATURE
                || kind == Trees.Kind.TALLPINE || kind == Trees.Kind.GIANT) ? DENSE_TREES : 1.0f;
        float size = 1.0f;
        if (SPRUCE[wood] && (kind == Trees.Kind.MATURE || kind == Trees.Kind.TALLPINE || kind == Trees.Kind.GIANT))
            size = SPRUCE_TALL;
        else if (ACACIA[wood] && kind == Trees.Kind.GIANT) size = ACACIA_GIANT;
        return Math.min(p * w * mix * size * dense, 1.0f);
    }

    /** A species' habitat (0 open .. 5 any) and cell (blocks), by its form: {habitat, cell}, or null. */
    public static int[] landmark(int i) {
        int lm = LANDMARK_OF[i];
        return lm < 0 ? null : new int[] {Trees.LANDMARKS[lm].habitat(), Trees.LANDMARKS[lm].cell()};
    }

    /** A species' patch, by its form (radius, fill, trees a chunk, spacing: Trees.Landmark), or null. */
    public static Trees.Landmark landmarkPatch(int i) {
        int lm = LANDMARK_OF[i];
        return lm < 0 ? null : Trees.LANDMARKS[lm];
    }

    /** Whether chunk offset (dx, dz) from a patch's middle is in a patch of this radius. */
    static boolean inPatch(int radius, int dx, int dz) {
        return dx * dx + dz * dz <= radius * radius + radius;
    }

    /** A species' expected trees a chunk where its habitat suits it fully. */
    private static float density(int i) {
        int lm = LANDMARK_OF[i];
        if (lm < 0) return 0.0f;
        Trees.Landmark l = Trees.LANDMARKS[lm];
        int r = l.radius();
        int chunks = 0;
        for (int dz = -r; dz <= r; dz++)
            for (int dx = -r; dx <= r; dx++) if (inPatch(r, dx, dz)) chunks++;
        float trees = l.per() <= 1 ? 1.0f : 1.0f + 0.8f * (float) (l.per() - 1);
        float cell = (float) l.cell();
        return (1.0f + l.fill() * ((float) chunks - 1.0f)) * trees * 256.0f / (cell * cell);
    }

    /** The middle chunk of a species' patch in its cell (chunk x, z), for the cell holding block x z. */
    public static int[] landmarkChunk(long seed, int i, int cell, int x, int z) {
        long m = chunkOf(seed, i, cell, x, z);
        return new int[] {(int) (m >> 32), (int) m};
    }

    private static long chunkOf(long seed, int i, int cell, int x, int z) {
        Trees.Landmark p = landmarkPatch(i);
        int r = p == null ? 0 : p.radius();
        int cx = Math.floorDiv(x, cell), cz = Math.floorDiv(z, cell);
        long n = Math.max((cell / 16) - 2 * r, 1);
        long h = Ops.mix(seed ^ 0x1A4D3A2CL, cx, cz, i);
        int mx = (cx * cell >> 4) + r + (int) Long.remainderUnsigned(h, n);
        int mz = (cz * cell >> 4) + r + (int) Long.remainderUnsigned(h >>> 24, n);
        return ((long) mx << 32) | (mz & 0xFFFFFFFFL);
    }

    /** Whether a species stands in the chunk holding block x z: only in its cell's patch, by its habitat's share. */
    private static boolean landmarkAllows(World world, int i, int x, int z) {
        int lm = LANDMARK_OF[i];
        if (lm < 0) return false;
        Trees.Landmark l = Trees.LANDMARKS[lm];
        int kx = x >> 4, kz = z >> 4;
        long m = chunkOf(world.seed(), i, l.cell(), x, z);
        int mx = (int) (m >> 32), mz = (int) m;
        if (!inPatch(l.radius(), kx - mx, kz - mz)) return false;
        double sum = 0.0;
        for (Spot s : landmarkSpots(world, i, kx, kz)) sum += s.chance();
        double fit = sum / 16.0 / Math.max((double) LANDMARK_DENSITY[i], 1e-9);
        double p = kx == mx && kz == mz ? fit : fit * (double) l.fill();
        return p > 0.0 && (double) unit(world.seed(), kx * 16, kz * 16, 0x1A4DL + i) < p;
    }

    /** A species' spot in a chunk: its block x z and its chance there. */
    public record Spot(int x, int z, float chance) {}

    /** A species' spots in chunk (kx, kz), on a 4-block lattice, where its chance is above nothing, likeliest first. */
    public static List<Spot> landmarkSpots(World world, int i, int kx, int kz) {
        List<Spot> v = new ArrayList<>(16);
        for (int k = 0; k < 16; k++) {
            int x = kx * 16 + 2 + (k % 4) * 4, z = kz * 16 + 2 + (k / 4) * 4;
            float p = treeChance(i, stand(world, x, z));
            if (p > 0.0f) v.add(new Spot(x, z, p));
        }
        v.sort((a, b) -> {
            int c = Float.compare(b.chance(), a.chance());
            if (c != 0) return c;
            c = Integer.compare(a.x(), b.x());
            return c != 0 ? c : Integer.compare(a.z(), b.z());
        });
        return v;
    }

    private static final boolean TREES_ON = !"off".equals(Surface.env("RANGES_TREES"));
    private static final boolean PLANTS_ON = !"off".equals(Surface.env("RANGES_PLANTS"));

    /** Whether Ranges plants its trees (stage 3). RANGES_TREES=off turns it off for the whole game. */
    public static boolean treesOn() {
        return TREES_ON;
    }

    /** The final ground's slope at x z (rise over run across 4 blocks), which sees the strata's walls and detail. */
    public static float groundSlope(World world, int x, int z) {
        float gx = (world.cachedColumn(x + 2, z).ground - world.cachedColumn(x - 2, z).ground) / 4.0f;
        float gz = (world.cachedColumn(x, z + 2).ground - world.cachedColumn(x, z - 2).ground) / 4.0f;
        return hypotF(gx, gz);
    }

    /** The same across 8 blocks (the biome lattice's own points). */
    static float groundSlopeWide(World world, int x, int z) {
        float gx = (world.cachedColumn(x + 4, z).ground - world.cachedColumn(x - 4, z).ground) / 8.0f;
        float gz = (world.cachedColumn(x, z + 4).ground - world.cachedColumn(x, z - 4).ground) / 8.0f;
        return hypotF(gx, gz);
    }

    /** Rust's f32::hypot. */
    static float hypotF(float x, float z) {
        return (float) Math.sqrt((double) x * x + (double) z * z);
    }

    /** Whether the water to_water blocks away is a stream's: a stream column within a block or two past it. */
    private static boolean nearStream(World world, int x, int z, float toWater) {
        float r = (float) Math.ceil(toWater) + 1.0f;
        for (int k = 0; k < 16; k++) {
            float a = (float) k * TAU / 16.0f;
            int px = x + (int) Ops.round(r * (float) Math.cos(a)), pz = z + (int) Ops.round(r * (float) Math.sin(a));
            if (world.cachedColumn(px, pz).channel != -1) return true;
        }
        return false;
    }

    // ---- plants (stage 4, docs/plants.md) --------------------------------------------------------------------------

    /** Whether Ranges plants its plant library (stage 4). RANGES_PLANTS=off turns it off for the whole game. */
    public static boolean plantsOn() {
        return PLANTS_ON;
    }

    /** What the plants know of a 4-block cell. Immutable; shared from the per-thread cache. */
    public static final class PlantSite {
        public final int biome;
        /** The stand's fields (0..1). */
        public final float grove, edge, wet;
        /** Facing the sun (south) on a slope: -1 shaded .. 1 sunny. */
        public final float sun;
        /** A rock face; stony; arid; a river (water across), not a rill. */
        public final boolean steep, stony, arid, river;
        /** 0..1.3: how lush the ground is. */
        public final float lush;

        PlantSite(int biome, float grove, float edge, float wet, float sun, boolean steep, boolean stony, boolean arid,
                boolean river, float lush) {
            this.biome = biome;
            this.grove = grove;
            this.edge = edge;
            this.wet = wet;
            this.sun = sun;
            this.steep = steep;
            this.stony = stony;
            this.arid = arid;
            this.river = river;
            this.lush = lush;
        }
    }

    private static final ThreadLocal<CellMemo<PlantSite>> SITES = ThreadLocal.withInitial(() -> new CellMemo<>(100_000));

    /** The plant site at the 4-block cell holding block x z, cached per thread. */
    public static PlantSite plantSite(World world, int x, int z) {
        CellMemo<PlantSite> memo = SITES.get();
        long key = cellKey(x, z);
        PlantSite s = memo.get(world.seed(), key);
        if (s != null) return s;
        s = siteAt(world, Math.floorDiv(x, 4) * 4 + 2, Math.floorDiv(z, 4) * 4 + 2);
        memo.put(world.seed(), key, s);
        return s;
    }

    private static PlantSite siteAt(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        Stand s = stand(world, x, z);
        long seed = world.seed();
        boolean stream = c.water > DRY && c.toSea > 2.0f;
        boolean river = stream && wideWater(world, x, z);
        boolean steep = groundSlope(world, x, z) >= 0.9f;
        float sun = (float) Math.sin(c.aspect) * smooth(0.03f, 0.25f, c.slope);
        float wet = stream ? 1.0f : s.wet;
        float lush = clampF(0.75f + (float) Ops.fbm(seed ^ 0x9A01L, x, z, 150.0, 2) * 1.2f + 0.25f * wet
                + 0.15f * c.humidity, 0.0f, 1.3f);
        return new PlantSite(s.biome, s.grove, s.edge, wet, sun, steep, s.stony, arid(c), river, lush);
    }

    /** A plant's own drift field at x z (0..1): its patches of ground, some 30 blocks across. */
    static float drift(long seed, int i, int x, int z) {
        return smooth(-0.16f, 0.04f, (float) Ops.fbm(seed ^ (0x9B00L + i), x, z, 30.0, 2));
    }

    /** Meadow flowers: one shared field whose bands each flower takes; where a slower field is high, mixed meadow. */
    static float meadowBand(long seed, int i, int x, int z) {
        double fx = x, fz = z;
        float f = remEuclidF(3.0f * (float) Ops.fbm(seed ^ 0x9A02L, fx, fz, 110.0, 2), 1.0f);
        float centre = fract((float) i * 0.618034f);
        float d = Math.abs(f - centre);
        d = Math.min(d, 1.0f - d);
        float band = 1.0f - smooth(0.12f, 0.2f, d);
        float mixed = smooth(0.25f, 0.4f, (float) Ops.fbm(seed ^ 0x9A03L, fx, fz, 70.0, 2));
        return Math.max(band, 0.6f * mixed);
    }

    private static float remEuclidF(float a, float b) {
        float r = a % b;
        return r < 0.0f ? r + Math.abs(b) : r;
    }

    /** The share of plant i's patch centres kept at block x z. */
    public static float plantChance(World world, int i, int x, int z) {
        PlantSite s = plantSite(world, x, z);
        int b = s.biome;
        if (b < 0) return 0.0f;
        float w = PLANT_WEIGHTS[b][i];
        if (w <= 0.0f) return 0.0f;
        long seed = world.seed();
        float open = 1.0f - s.grove;
        float shady = Math.max(-s.sun, 0.0f);
        float soil = s.stony ? 0.25f : 1.0f;
        float dry = s.arid ? 1.0f : 0.0f;
        float sunny = Math.max(s.sun, 0.0f);
        float p = switch (Plants.PLANTS[i].community()) {
            case GRASS -> s.lush * soil * (1.0f - 0.7f * dry) * (0.85f * open + 0.4f * s.edge + 0.55f * s.grove);
            case MEADOW -> s.lush * soil * (1.0f - dry) * open * (1.0f - 0.7f * s.edge) * (0.5f + 0.5f * sunny)
                    * meadowBand(seed, i, x, z);
            case EDGE -> (0.4f + 0.6f * s.lush) * soil * (0.9f * s.edge + 0.12f * open) * drift(seed, i, x, z);
            case SHADE -> (0.5f + 0.5f * s.lush) * soil * (0.9f * s.grove + 0.35f * s.edge + 0.3f * shady)
                    * drift(seed, i, x, z);
            case WATER -> 0.9f * s.wet * (s.river ? 1.6f : 1.0f);
            case CLIFF -> s.steep ? 0.8f : 0.0f;
            case DRY -> (0.5f + 0.5f * sunny) * soil * (0.55f + 0.45f * dry) * (0.85f * open + 0.4f * s.edge);
            case ARID -> (0.9f * dry + 0.2f * sunny * (1.0f - s.wet)) * (0.5f + 0.5f * drift(seed, i, x, z));
            case RARE -> 0.5f * open * s.lush * soil;
        };
        return clampF(p * w, 0.0f, 1.0f);
    }
}
