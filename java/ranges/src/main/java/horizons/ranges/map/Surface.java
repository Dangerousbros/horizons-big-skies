package horizons.ranges.map;

import static horizons.ranges.map.Column.DRY;

/**
 * What the ground is made of where the map shapes it, for Ranges' surface rule (port of continents/surface.rs): four
 * fields of the map that the rule reads as noises ({@code ranges:continents/slope}, {@code /strata}, {@code /snow},
 * {@code /cover}; the glue adds them and the rule, and answers them from {@link #field}):
 *
 * <ul>
 *   <li>slope: how steep the map's ground is at a column (rise over run), so cliffs and mountain faces are bare rock
 *       however they face;
 *   <li>strata: the rock of a bed at a block, in beds a few blocks thick that keep their height across a range, of
 *       rocks that follow the climate;
 *   <li>snow: how far a block stands above the snow line;
 *   <li>cover: what grows on an arch's top, what a stream's bed is made of, and on dry land ({@link #landCover}) the
 *       ground's cover by the lie of the land (a cover code), else -1 (the biome's own ground).
 * </ul>
 *
 * The fields read the world whose generator was built last ({@link #setCurrent}): a game has one world open at a time.
 */
public final class Surface {
    private Surface() {}

    /** The fields, as the surface rule names them ({@code ranges:continents/<name>}), in the order of their ids. */
    public static final String[] FIELDS = {"slope", "strata", "snow", "cover"};
    /** A field's noise is defined with octave FIELD_OCTAVE + id and amplitude MARK (Horizon's way to know it). */
    public static final int FIELD_OCTAVE = -32;
    public static final double MARK = 500_000.0;
    public static final float MARK_FLOOR = 100_000.0f;

    /** The rocks the strata are made of, by index (the surface rule's blocks; the last three are the seams' ores). */
    public static final String[] ROCKS = {
        "minecraft:stone", "minecraft:andesite", "minecraft:tuff", "minecraft:calcite", "minecraft:diorite",
        "minecraft:granite", "minecraft:deepslate", "minecraft:sandstone", "minecraft:smooth_sandstone",
        "minecraft:terracotta", "minecraft:orange_terracotta", "minecraft:white_terracotta",
        "minecraft:brown_terracotta", "minecraft:yellow_terracotta", "minecraft:red_terracotta",
        "minecraft:light_gray_terracotta", "minecraft:basalt", "minecraft:coal_ore", "minecraft:iron_ore",
        "minecraft:copper_ore",
    };
    static final int BASALT = 16, COAL = 17, IRON = 18, COPPER = 19;
    /** Each climate's rock for each kind of bed (indices into ROCKS), and their second suites by region. */
    static final int[] TEMPERATE = {0, 1, 3, 2, 4, 1};
    static final int[] COLD = {0, 1, 3, 6, 4, 2};
    static final int[] HUMID_WARM = {0, 5, 3, 2, 4, 1};
    static final int[] TEMPERATE_B = {0, 4, 3, 5, 4, 1};
    static final int[] COLD_B = {6, 0, 3, BASALT, 2, BASALT};
    static final int[] HUMID_WARM_B = {1, 5, 3, 6, 5, 0};
    static final int[] DRY_WARM = {7, 8, 11, 10, 13, 9};
    static final int[] HOT = {9, 10, 11, 12, 13, 14};

    /** How steep (rise over run, at the map's ground) ground is bare rock: the rule's threshold. */
    public static final double STEEP = 1.0;
    /** The snow line (absolute y) at temperature 0, and how far it moves for each unit of temperature. */
    static final double SNOW_LINE = 178.0, SNOW_LAPSE = 115.0;
    /** Above this ground height the rock's climate cools by one unit for each ALPINE_LAPSE blocks. */
    static final double ALPINE = 95.0, ALPINE_LAPSE = 200.0;
    /** The beds from y -64 up: each y's kind, before the warp. */
    static final int BED_LOW = -64, BED_SPAN = 512;

    private record Current(World world, byte[] beds) {}

    private static volatile Current current;
    /** Bumped with each setCurrent, so a memo of another world's is not read. */
    private static volatile long epoch = 1;

    /** The world whose generator is being built: the fields read it from now on. */
    public static void setCurrent(long seed) {
        World world = World.of(seed);
        current = new Current(world, beds(world.seed()));
        epoch++;
    }

    /** The field with this id at a block (2D fields ignore y); with no Ranges world: nothing steep, no rock, no snow. */
    public static float field(int id, double x, double y, double z) {
        Current c = current;
        if (c == null) return id == 2 ? -1000.0f : -1.0f;
        int bx = (int) Math.floor(x), bz = (int) Math.floor(z);
        if (id == 0 || id == 3) {
            // the 2D fields: the rule asks them for every block of a column and every condition, so once a column
            if (x == bx && z == bz) {
                Flat f = FLAT.get();
                long e = epoch;
                if (f.x != bx || f.z != bz || f.epoch != e) {
                    f.x = bx;
                    f.z = bz;
                    f.epoch = e;
                    f.slope = Float.NaN;
                    f.cover = Float.NaN;
                }
                if (id == 0) {
                    if (Float.isNaN(f.slope)) f.slope = flat(c, 0, x, z, bx, bz);
                    return f.slope;
                }
                if (Float.isNaN(f.cover)) f.cover = flat(c, 3, x, z, bx, bz);
                return f.cover;
            }
            return flat(c, id, x, z, bx, bz);
        }
        switch (id) {
            case 1: {
                int fy = (int) Math.floor(y);
                Memo m = STRATA.get();
                long e = epoch;
                if (m.x == bx && m.y == fy && m.z == bz && m.epoch == e) return (float) (double) m.value;
                double v = strata(c, bx, y, bz);
                m.set(bx, fy, bz, e, (float) v);
                return (float) v;
            }
            case 2:
                return (float) snow(c.world, bx, y, bz);
            default:
                return -1.0f;
        }
    }

    private static final class Flat {
        int x, z;
        long epoch;
        float slope = Float.NaN, cover = Float.NaN;
    }

    private static final ThreadLocal<Flat> FLAT = ThreadLocal.withInitial(Flat::new);

    /** The 2D fields, slope (0) and cover (3), at column x z. */
    private static float flat(Current c, int id, double x, double z, int bx, int bz) {
        switch (id) {
            case 0: {
                // an arch is bare rock, and the ground under a sea arch; a desert window's fin above its sill
                Arch a = Arch.near(c.world, bx, bz);
                boolean arch = a != null && a.covers(x, z)
                        && (a.kind == Arch.Kind.SEA || ground(c.world, bx, bz) > a.base + 1.0);
                return arch ? 10.0f : (float) slope(c.world, bx, bz);
            }
            case 3: {
                Arch a = Arch.near(c.world, bx, bz);
                // a sea arch's top grown over, in patches of moss and turf
                if (a != null && a.kind == Arch.Kind.SEA && a.covers(x, z))
                    return Ops.perlin(c.world.seed() ^ 0xC0BEL, x / 6.0, z / 6.0) > -0.15 ? 1.0f : 2.0f;
                // the bed of a stream: gravel, sand, clay, mud, rock, dirt or coarse dirt, where no sapling survives
                if (submerged(c.world, bx, bz) || barOrWash(c.world, bx, bz)) return bed(c.world, bx, bz);
                if (!groundOn()) return -1.0f;
                return (float) landMemo(c.world, bx, bz);
            }
            default:
                return -1.0f;
        }
    }

    /** The last block a field was asked at, and its answer (Rust's thread-local memo cells). */
    private static final class Memo {
        int x, y = Integer.MIN_VALUE, z;
        long epoch;
        float value;

        void set(int x, int y, int z, long epoch, float value) {
            this.x = x;
            this.y = y;
            this.z = z;
            this.epoch = epoch;
            this.value = value;
        }
    }

    private static final ThreadLocal<Memo> WOODED = ThreadLocal.withInitial(Memo::new);
    private static final ThreadLocal<Memo> STRATA = ThreadLocal.withInitial(Memo::new);

    private static final boolean GROUND_ON = !"off".equals(env("RANGES_GROUND"));

    static String env(String name) {
        String v = System.getenv(name);
        return v == null ? null : v.trim();
    }

    /** Whether the dry land's cover and the seams are on: RANGES_GROUND=off turns them off for the whole game. */
    public static boolean groundOn() {
        return GROUND_ON;
    }

    /** The land's cover by column, kept for the last thousand or so columns (per thread). */
    private static final class Lands {
        static final int SLOTS = 1024;
        final long[] epochs = new long[SLOTS];
        final int[] xs = new int[SLOTS], zs = new int[SLOTS];
        final float[] values = new float[SLOTS];

        Lands() {
            java.util.Arrays.fill(zs, Integer.MIN_VALUE);
        }
    }

    private static final ThreadLocal<Lands> LANDS = ThreadLocal.withInitial(Lands::new);

    private static double landMemo(World world, int x, int z) {
        Lands t = LANDS.get();
        long e = epoch;
        int slot = (((x * 0x9E3779B1) ^ (z * 0x85EBCA77)) >>> 22) % Lands.SLOTS;
        if (t.epochs[slot] == e && t.xs[slot] == x && t.zs[slot] == z) return t.values[slot];
        double v = landCover(world, x, z);
        t.epochs[slot] = e;
        t.xs[slot] = x;
        t.zs[slot] = z;
        t.values[slot] = (float) v;
        return v;
    }

    /** The field's id from its first layer's frequency (2^(FIELD_OCTAVE + id)). */
    public static int fieldId(double frequency) {
        return (int) Ops.round(Math.log(frequency) / Math.log(2.0) - FIELD_OCTAVE);
    }

    /** Whether map water stands over the ground at a column. */
    static boolean submerged(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        return c.water != DRY && (double) c.water > ground(world, x, z) + 0.5;
    }

    /** A stream's channel, cut into the ground as the chunk is made: its bed laid under where the water will be. */
    static boolean barOrWash(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        return c.bed != 0 && c.water != DRY;
    }

    /** What the bed is made of at a stream's column (with none given, gravel). */
    static float bed(World world, int x, int z) {
        int b = world.cachedColumn(x, z).bed;
        return b == 0 ? (float) World.GRAVEL : (float) b;
    }

    /** The ground's height at a column. */
    static double ground(World world, int x, int z) {
        return world.cachedColumn(x, z).ground;
    }

    /** Rise over run of the ground at a column, over 3 blocks either way. */
    public static double slope(World world, int x, int z) {
        final int d = 3;
        double gx = ground(world, x + d, z) - ground(world, x - d, z);
        double gz = ground(world, x, z + d) - ground(world, x, z - d);
        double s = Math.hypot(gx, gz) / (double) (2 * d);
        // (a tropical island is sand and soil, never a bare face)
        return world.cachedColumn(x, z).isle ? Math.min(s, 0.6) : s;
    }

    /** The beds of a world: kinds and thicknesses drawn from its seed, the common rock thickest. */
    static byte[] beds(long seed) {
        long state = seed ^ (0x5EEDBED5L * 0x9E3779B97F4A7C15L);
        byte[] out = new byte[BED_SPAN];
        int n = 0;
        while (n < BED_SPAN) {
            state += 0x9E3779B97F4A7C15L;
            long z = state;
            z = (z ^ (z >>> 30)) * 0xBF58476D1CE4E5B9L;
            z = (z ^ (z >>> 27)) * 0x94D049BB133111EBL;
            long r = z ^ (z >>> 31);
            // kind: the common rock about 40% of beds, its partner a quarter, the contrasting thin beds the rest
            int m = (int) Long.remainderUnsigned(r, 20);
            int kind = m <= 7 ? 0 : m <= 12 ? 1 : m <= 14 ? 2 : m <= 16 ? 3 : m <= 18 ? 4 : 5;
            long q = r >>> 8;
            long thick = switch (kind) {
                case 0 -> 2 + Long.remainderUnsigned(q, 5);
                case 1 -> 2 + Long.remainderUnsigned(q, 3);
                case 2, 4 -> 1 + Long.remainderUnsigned(q, 2);
                default -> 1 + Long.remainderUnsigned(q, 3);
            };
            for (long k = 0; k < thick && n < BED_SPAN; k++) out[n++] = (byte) kind;
        }
        return out;
    }

    /** The rock (index into ROCKS) of the bed at a block. */
    private static double strata(Current c, int x, double y, int z) {
        long s = c.world.seed();
        double fx = x, fz = z;
        // the beds bend gently across a range, and dip a little one way; ragged at a face
        double warp = 9.0 * Ops.fbm(s ^ 0x57A7L, fx, fz, 700.0, 2) + 3.0 * Ops.fbm(s ^ 0x57A8L, fx, fz, 160.0, 1);
        warp = warp + 6.0 * Ops.perlin(s ^ 0x57ABL, fx / 45.0, fz / 45.0)
                + 2.2 * Ops.perlin(s ^ 0x57ACL, fx / 9.0, fz / 9.0)
                + 0.9 * Ops.perlin(s ^ 0x57AEL, fx / 3.0, fz / 3.0);
        double blockY = y;
        int yy = (int) Math.floor(y + warp) - BED_LOW;
        // lenses: a bed pinches out here and there, the one over it taking its place
        double lens = Ops.perlin(s ^ 0x57ADL, fx / 30.0 + blockY / 9.0, fz / 30.0 - blockY / 11.0);
        int kind = lens > 0.3 ? bedAt(c, yy + 3) : lens < -0.45 ? bedAt(c, yy - 2) : bedAt(c, yy);
        Column col = c.world.cachedColumn(x, z);
        // the climate's edges interlock; high ground is colder
        double t = (double) col.temperature + 0.08 * Ops.fbm(s ^ 0x57A9L, fx, fz, 300.0, 2)
                - alpineCooling(col.ground);
        double h = col.humidity;
        boolean region = Ops.fbm(s ^ 0x57AAL, fx, fz, 2500.0, 2) > 0.1;
        int[] palette;
        boolean soft;
        if (t > 0.5 && h < 0.1) {
            palette = HOT;
            soft = true;
        } else if (t > 0.2 && h < -0.1) {
            palette = DRY_WARM;
            soft = true;
        } else if (t < -0.35) {
            palette = region ? COLD_B : COLD;
            soft = false;
        } else if (t > 0.2) {
            palette = region ? HUMID_WARM_B : HUMID_WARM;
            soft = false;
        } else {
            palette = region ? TEMPERATE_B : TEMPERATE;
            soft = false;
        }
        // a small seam of ore in a dark bed, where a face exposes it (not in the soft rock)
        if (kind == 3 && !soft && groundOn()) {
            int ore = seam(c, x, blockY, z, t);
            if (ore >= 0) return ore;
        }
        return palette[kind];
    }

    private static int bedAt(Current c, int y) {
        return c.beds[Math.max(0, Math.min(BED_SPAN - 1, y))];
    }

    /** Seams: lenses of ore a few blocks long in a dark bed, this share of it, only in a face. */
    public static final double SEAM_SHARE = 0.3;

    /** The seam's ore at a block (an index into ROCKS), or -1 (Rust's None). */
    private static int seam(Current c, int x, double y, int z, double t) {
        long s = c.world.seed();
        // lenses: cells 3 blocks along, a block high
        long h = Ops.mix(s ^ 0x5EA3L, Math.floorDiv(x, 3), (long) Math.floor(y), Math.floorDiv(z, 3));
        double u = (double) (h >>> 11) / (double) (1L << 53);
        if (u >= SEAM_SHARE || slope(c.world, x, z) < STEEP) return -1;
        if (!(ground(c.world, x + 1, z) < y || ground(c.world, x - 1, z) < y || ground(c.world, x, z + 1) < y
                || ground(c.world, x, z - 1) < y))
            return -1;
        int k = (int) ((h >>> 3) & 7);
        if (!(t > 0.2)) return k <= 4 ? COAL : IRON;
        return k <= 3 ? COPPER : k <= 5 ? IRON : COAL;
    }

    // ---- cover codes ---------------------------------------------------------------------------------------------

    /** Podzol, rooted dirt, cobblestone and mossy cobblestone: cover codes past the beds'. */
    public static final double PODZOL = 10.0, ROOTED_DIRT = 11.0, COBBLESTONE = 12.0, MOSSY_COBBLESTONE = 13.0;
    /** Stage 4's breaks in the snowfields and deserts. */
    public static final double PACKED_ICE = 14.0, RED_SAND = 15.0, SANDSTONE = 16.0, TERRACOTTA = 17.0, OUTCROP = 18.0;
    /** How exposed snowfield ground must be to be blown bare (stage 6). */
    static final double SCOUR = 0.55;
    /** Stage 5's landforms: a hot pool's bed, a basalt crag's top, a glacier tongue's blue ice. */
    public static final double MAGMA = 19.0, BASALT_TOP = 20.0, BLUE_ICE = 21.0;
    /** A landform's rock all down its sides (strata rock; basalt). */
    public static final double FORM_ROCK = 22.0, FORM_BASALT = 23.0;
    /** A volcano's rock: tuff and andesite on its cone, blackstone in its crater. */
    public static final double TUFF = 24.0, BLACKSTONE = 25.0, ANDESITE = 26.0;
    static final double MOSS = 1.0, ROCK = 7.0;

    /** Whether a cover code is stony ground no tree roots in (gravel, bare rock, scree). */
    public static boolean stony(double code) {
        return code == 3.0 || code == ROCK || code == COBBLESTONE || code == MOSSY_COBBLESTONE || code == PACKED_ICE
                || code == SANDSTONE || code == TERRACOTTA || code == OUTCROP || code == BASALT_TOP
                || code == BLUE_ICE || code == FORM_ROCK || code == FORM_BASALT;
    }

    /** How far from the sea's water the shore's strip reaches: no soil in it. */
    public static final int SEA_STRIP = 3;
    /** How far in a rocky shore's bare rock shelf reaches from the sea's water. */
    public static final int SHELF = 9;

    /** Whether the sea's water lies within SEA_STRIP blocks of the column. */
    public static boolean touchesSea(World world, int x, int z) {
        return seaWithin(world, x, z, SEA_STRIP);
    }

    private static boolean sea(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        return c.ground < 62.0f && c.water <= DRY && c.toSea <= 0.0f;
    }

    /** Whether the sea's water lies within r blocks of the column, sideways or diagonally. */
    public static boolean seaWithin(World world, int x, int z, int r) {
        // (nearest ring first: most shore columns find the sea a block or two off)
        for (int k = 1; k <= r; k++)
            for (int d = -k; d <= k; d++)
                if (sea(world, x + d, z - k) || sea(world, x + d, z + k)
                        || (d != -k && d != k && (sea(world, x - k, z + d) || sea(world, x + k, z + d))))
                    return true;
        return false;
    }

    /** The shore strip's cover at a column by the sea. */
    private static double seaStrip(World world, int x, int z, Column c, double s) {
        double[] p = world.mapPoint(x, z);
        int klass = Ecology.klass(c);
        double k = Ops.perlin(world.seed() ^ 0xC0A1L, x / 14.0, z / 14.0);
        if (Ecology.surface(world, x, z, c) == Ecology.B.MANGROVE_SWAMP.ordinal()) return World.MUD;
        if (c.isle) return World.SAND;
        // (a steepish bank: bare rock and its scree)
        if (s > 0.7) return k > 0.2 ? ROCK : World.GRAVEL;
        if (Ecology.arid(c)) return s > 0.35 ? TERRACOTTA : RED_SAND;
        if (klass == 0 || Ecology.spruceShore(world, x, z, c)) return World.GRAVEL;
        // (an exposed stony shore: bare rock, its shingle between)
        if (Ecology.surface(world, x, z, c) == Ecology.B.STONY_SHORE.ordinal()) return k > -0.4 ? ROCK : World.GRAVEL;
        return switch (World.shoreKind(world.seed(), p[0], p[1], c.temperature)) {
            case World.SHORE_BOULDERS -> k > 0.25 ? COBBLESTONE : World.GRAVEL;
            case World.SHORE_SHINGLE -> World.GRAVEL;
            case World.SHORE_ROCKY -> k > -0.6 ? ROCK : World.GRAVEL;
            default -> klass <= 1 && k > 0.4 ? World.GRAVEL : World.SAND;
        };
    }

    /** A volcano's cover: magma under its crater's lava, blackstone in the crater, tuff and andesite down the cone. */
    public static double volcanoCover(long seed, int x, int z, Column c) {
        Peaks.At v = c.volcano;
        if (v.hasLava()) return MAGMA;
        double fx = x, fz = z;
        double patch = Ops.perlin(seed ^ 0xA5A1L, fx / 9.0, fz / 9.0);
        if (v.crater()) return patch > 0.35 ? FORM_BASALT : BLACKSTONE;
        if (v.t() < 0.2f) return patch > -0.1 ? FORM_BASALT : BLACKSTONE;
        // (streaks running down the cone)
        double streak = Ops.perlin(seed ^ 0xA5A2L, fx / 7.0, fz / 7.0) + 0.6 * patch;
        if (streak > 0.55) return World.GRAVEL;
        if (streak < -0.45) return ANDESITE;
        return TUFF;
    }

    /** What covers dry land at a column (a cover code), or -1 for the biome's own ground. */
    public static double landCover(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        if (c.water > DRY) return -1.0;
        // a volcano's cone, steep or not
        if (c.peak == 2 && c.volcano.t() < 0.8f) return volcanoCover(world.seed(), x, z, c);
        // a tropical island: sand on its shallows and rim, the biome's own ground inside
        if (c.isle) return c.toSea < 9.0f || touchesSea(world, x, z) ? World.SAND : -1.0;
        if (c.ground < Ecology.SEA - 1.0f) {
            // a warm sea's shallows, a few blocks deep: sand
            if (c.ground >= Ecology.SEA - 5.0f && c.toSea <= 0.0f && Ecology.klass(c) >= 3) return World.SAND;
            return -1.0;
        }
        double g = c.ground;
        // a landform's own cover
        double[] p = world.mapPoint(x, z);
        double px = p[0], pz = p[1];
        double form = c.isle ? Double.NaN : Landform.cover(world, px, pz, g);
        if (form == FORM_ROCK || form == FORM_BASALT) return form;
        double s = slope(world, x, z);
        if (s >= STEEP) return -1.0;
        if (!Double.isNaN(form)) return form;
        // the sea's shore strip: no soil within SEA_STRIP blocks of the sea's water
        if (c.toSea < 40.0f && c.ground < 90.0f && touchesSea(world, x, z)) return seaStrip(world, x, z, c, s);
        // a rocky shore's wave-cut shelf: bare rock a few blocks further in, low and level
        if (c.toSea < 14.0f && c.ground < 65.0f && s < 0.6 && Ecology.klass(c) >= 1 && !Ecology.arid(c)) {
            double[] q = world.mapPoint(x, z);
            boolean rocky = World.shoreKind(world.seed(), q[0], q[1], c.temperature) == World.SHORE_ROCKY
                    || Ecology.surface(world, x, z, c) == Ecology.B.STONY_SHORE.ordinal();
            if (rocky && seaWithin(world, x, z, SHELF)) {
                double k = Ops.perlin(world.seed() ^ 0xC0A1L, x / 14.0, z / 14.0);
                return k > -0.4 ? ROCK : World.GRAVEL;
            }
        }
        long seed = world.seed();
        double fx = x, fz = z;
        // patches: ragged blobs a dozen blocks across; and a slower field that tips each place one way or the other
        double patch = Ops.perlin(seed ^ 0xC0A1L, fx / 14.0, fz / 14.0)
                + 0.45 * Ops.perlin(seed ^ 0xC0A2L, fx / 5.0, fz / 5.0);
        double region = Ops.perlin(seed ^ 0xC0A3L, fx / 70.0, fz / 70.0);
        int klass = Ecology.klass(c);
        double wet = c.humidity;
        double sin = (float) Math.sin(c.aspect), cos = (float) Math.cos(c.aspect);
        // a wall above: the ground 5 blocks off stands well over this
        double a0 = ground(world, x + 5, z), a1 = ground(world, x - 5, z), a2 = ground(world, x, z + 5),
                a3 = ground(world, x, z - 5);
        double high = Math.max(Math.max(Math.max(Math.max(g, a0), a1), a2), a3) - g;
        // how far the ground stands over (convex) or under (a hollow) the ground about it
        double convex = g - (0.0 + a0 + a1 + a2 + a3) / 4.0;
        // scree at a wall's foot and on ground nearly steep enough to be bare
        if ((high > 6.0 || s > 0.7) && patch > -0.45) {
            if (klass >= 2 && wet > 0.1 && patch > 0.45) return MOSSY_COBBLESTONE;
            return patch > 0.2 ? COBBLESTONE : World.GRAVEL;
        }
        // bare rock where the ground is exposed: high and steepish, or a slope facing the wind off the sea
        boolean exposed = (c.tier > 95.0f && s > 0.4) || (c.toSea < 220.0f && s > 0.45 && cos < -0.5);
        if (exposed && patch > -0.35) return ROCK;
        if (klass == 0 || g > snowLine(c.temperature)) return snowfield(world, x, z, c, s, patch, region, convex);
        // mid slopes: bare rock and gravel among the turf
        if (s > 0.38 && patch > 0.42) return ROCK;
        if (s > 0.3 && patch < -0.62) return World.GRAVEL;
        if (g - 63.0 < 5.0 && c.toSea < 11.0f) {
            // the shore, by its kind
            double k = patch + 0.4 * region;
            double gravel = World.GRAVEL;
            // a cold shore with the spruce down to it: shingle at the waterline only, the wood's ground behind
            if (Ecology.spruceShore(world, x, z, c)) return g < 64.0 && k > -0.5 ? gravel : -1.0;
            // (fewer patches of shingle on a warm sea's sand)
            double warm = klass >= 3 ? 0.5 : 0.3;
            return switch (World.shoreKind(seed, px, pz, c.temperature)) {
                case World.SHORE_COVE -> k > 0.7 ? gravel : -1.0;
                case World.SHORE_BOULDERS -> {
                    if (k > 0.25) yield wet > 0.0 && k > 0.6 ? MOSSY_COBBLESTONE : COBBLESTONE;
                    yield k < -0.35 ? ROCK : gravel;
                }
                case World.SHORE_SHINGLE -> k > -0.45 ? gravel : -1.0;
                case World.SHORE_ROCKY -> convex > -0.3 && k > -0.5 ? ROCK : gravel;
                default -> k > 0.35 + warm ? gravel : -1.0;
            };
        }
        if (Ecology.arid(c)) return desert(seed, x, z, c, s, patch, region);
        // a stream's mouth: mud and clay where it meets the sea
        if (c.toSea < 45.0f && c.toWater < 10.0f && c.toWater < c.toSea - 1.0f) {
            double k = patch + 0.4 * region;
            if (k > 0.15) return World.MUD;
            if (k < -0.45) return World.CLAY;
        }
        // a stream's banks: gravel bars, sand, mud in the warm wet country, clay, moss
        if (c.toWater < c.toSea - 1.0f && c.toWater <= 3.0f) {
            double k = patch + 0.5 * region;
            if (k > 0.5) return World.GRAVEL;
            if (k > 0.2) return klass >= 3 && wet > 0.0 ? World.MUD : World.SAND;
            if (k < -0.55) return World.CLAY;
            if (k < -0.3 && wet > 0.0) return MOSS;
            return -1.0;
        }
        // wet flats near water: mud in the warm, moss and clay in the temperate and cold
        if (wet > 0.05 && c.slope < 0.1f && c.toWater < 60.0f) {
            if (klass >= 3 && patch > -0.1) return World.MUD;
            if (klass == 2 && patch < -0.35 && c.toWater < 25.0f) return World.MUD;
            if (patch > 0.15) return MOSS;
            if (patch < -0.6) return World.CLAY;
        }
        // shaded slopes: moss, podzol, rooted dirt under the trees
        if (c.slope > 0.05f && sin < -0.4 && wet > -0.15) {
            if (patch > 0.25) return MOSS;
            if (patch < -0.35) return klass <= 1 ? PODZOL : ROOTED_DIRT;
        }
        // dry, sunny or steepish ground: coarse dirt, gravel
        if ((wet < -0.1 || (sin > 0.4 && c.slope > 0.08f)) && s > 0.15) {
            if (patch > 0.1) return World.COARSE_DIRT;
            if (patch < -0.5) return World.GRAVEL;
        }
        // and everywhere a little: the cold's podzol and coarse dirt, elsewhere coarse and rooted dirt
        double k = patch + 0.35 * region;
        if (klass == 1 && k > 0.45) return PODZOL;
        if (klass == 1 && k < -0.5) return World.COARSE_DIRT;
        if (k > 0.6) return World.COARSE_DIRT;
        if (k < -0.65) return ROOTED_DIRT;
        return -1.0;
    }

    /** A snowfield's ground (frozen country, or above the snow line): mostly snow, broken by rock, scour and ice. */
    private static double snowfield(World world, int x, int z, Column c, double s, double patch, double region,
            double convex) {
        long seed = world.seed();
        double fx = x, fz = z;
        double g = c.ground;
        // the snow kept in the hollows and on the lee slopes; the ridges, knolls and windward slopes blown bare
        double aspectCos = Math.cos((double) c.aspect);
        boolean lee = aspectCos > 0.35 && c.slope > 0.1f;
        boolean hollow = convex < -0.7;
        if (s > 0.45 && !hollow) {
            double band = Ops.remEuclid((g + 3.0 * Ops.perlin(seed ^ 0xC0B5L, fx / 24.0, fz / 24.0)) / 5.0, 2.0);
            if (band < 1.1) return ROCK;
        }
        boolean windward = aspectCos < -0.3 && c.slope > 0.08f;
        double blown = convex + 0.8 * patch + (windward ? 0.7 : 0.0) - (lee ? 0.8 : 0.0);
        if (!hollow && blown > SCOUR) {
            // (the snow still in a few drift lines across it)
            double line = (fx * 0.6 - fz * 0.8 + 5.0 * Ops.perlin(seed ^ 0xC0B6L, fx / 18.0, fz / 18.0)) / 4.0;
            if (Math.sin(line) > 0.75) return -1.0;
            double k = patch + 0.5 * region;
            if (k > 0.35) return OUTCROP;
            if (k > -0.1) return World.GRAVEL;
            if (k > -0.45) return World.COARSE_DIRT;
            return PACKED_ICE;
        }
        // outcrops: steepish ground and knolls
        double knoll = Ops.perlin(seed ^ 0xC0B1L, fx / 9.0, fz / 9.0);
        if ((s > 0.3 && patch > 0.15) || knoll > 0.55) return OUTCROP;
        // wind-scoured ground, the snow in drift lines across it
        double scoured = region + 0.35 * Ops.perlin(seed ^ 0xC0B2L, fx / 30.0, fz / 30.0);
        if (scoured > 0.35) {
            double line = (fx * 0.8 + fz * 0.6 + 6.0 * Ops.perlin(seed ^ 0xC0B3L, fx / 20.0, fz / 20.0)) / 5.0;
            // (vanilla's freeze lays a snow layer over these; the glue lifts it off again: ranges:ground/thaw)
            if (Math.sin(line) > 0.1) return -1.0;
            if (patch > 0.2) return OUTCROP;
            if (patch < -0.3) return PACKED_ICE;
            return World.GRAVEL;
        }
        // ice in the flat hollows
        if (c.slope < 0.08f && patch < -0.4) return PACKED_ICE;
        return -1.0;
    }

    /** A desert's ground: mostly sand, with rock, gravel pans, sandstone, drifts of red sand, scrub ground. */
    private static double desert(long seed, int x, int z, Column c, double s, double patch, double region) {
        double fx = x, fz = z;
        if (s > 0.35 && patch > 0.15) return ROCK;
        // drifts: ragged patches some tens of blocks across
        double wx = fx + 30.0 * Ops.fbm(seed ^ 0xC0B5L, fx, fz, 80.0, 2);
        double wz = fz + 30.0 * Ops.fbm(seed ^ 0xC0B6L, fx, fz, 80.0, 2);
        if (Ops.fbm(seed ^ 0xC0B4L, wx, wz, 40.0, 2) > 0.45) return s > 0.15 || region > 0.2 ? TERRACOTTA : RED_SAND;
        if (c.slope < 0.05f && patch < -0.45) return World.GRAVEL;
        if (region > 0.25 && patch > 0.35) return SANDSTONE;
        if (c.toWater < 6.0f && c.toWater < c.toSea - 1.0f) return World.COARSE_DIRT;
        if (patch + 0.4 * region < -0.6) return World.COARSE_DIRT;
        return -1.0;
    }

    /** How much colder the rock's climate is on ground this high (absolute y). */
    public static double alpineCooling(double ground) {
        return Math.max(ground - ALPINE, 0.0) / ALPINE_LAPSE;
    }

    /** The snow line (absolute y) where the climate's temperature is t, before its local wobble. */
    public static double snowLine(double t) {
        return SNOW_LINE + SNOW_LAPSE * Ops.clamp(t, -0.8, 0.9);
    }

    /** How far a block stands above the snow line. */
    private static double snow(World world, int x, double y, int z) {
        long s = world.seed();
        Column col = world.cachedColumn(x, z);
        double line = snowLine(col.temperature) + 10.0 * Ops.fbm(s ^ 0x5A0EL, x, z, 400.0, 2);
        double over = y - line;
        // stage 3's trees root in soil, not in a snow block: under a grove, its edge and the treeline's patches of
        // krummholz the ground is the biome's own
        if (over > 0.0 && Ecology.treesOn()) {
            Memo m = WOODED.get();
            long e = epoch;
            double w;
            if (m.x == x && m.y == 0 && m.z == z && m.epoch == e) {
                w = m.value;
            } else {
                w = wooded(world, x, z);
                m.set(x, 0, z, e, (float) w);
            }
            if (w > 0.0) return -1.0;
        }
        return over;
    }

    /** Whether trees stand at x z (stage 3's stands): a grove or its edge, or a patch in the treeline's band. */
    static int wooded(World world, int x, int z) {
        Ecology.Stand s = Ecology.stand(world, x, z);
        boolean patch = s.alpine > 0.2f && Ops.fbm(world.seed() ^ 0x5A0FL, x, z, 12.0, 2) > 0.05;
        return s.grove > 0.5f || s.edge > 0.3f || patch ? 1 : 0;
    }
}
