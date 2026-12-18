package horizons.ranges.map.caves.upper;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ecology;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Biome;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.Caves.Chunk;
import horizons.ranges.map.caves.Caves.Kind;
import horizons.ranges.map.caves.Caves.Look;
import horizons.ranges.map.caves.Caves.Sense;
import horizons.ranges.map.caves.Caves.Site;
import java.util.ArrayList;
import java.util.List;

/**
 * Port of continents/caves/upper/mod.rs: the upper (natural) tier of the caves (docs/caves-upper.md), caves shaped by
 * the land over them, from the surface down to the tier line ({@link Caves#UPPER_FULL}):
 * <ul>
 *   <li>karst under the humid calcite country ({@link Karst}): passages on the bedding, chambers, sinkholes;
 *   <li>lava tubes down the volcanoes' flanks ({@link Tubes}), with skylights;
 *   <li>ice: glacier caves and the cold country's iced caves ({@link Ice}, at decoration);
 *   <li>sea caves carried on inland ({@link Sea});
 *   <li>halls under high relief ({@link Halls});
 *   <li>the water table ({@link Table}): cave lakes level with the nearest river or sea.
 * </ul>
 * Every shape is a function of the map alone, worked out a column at a time as spans of blocks ({@link Span}), so the
 * chunk fill, the preview and the tests agree.
 */
public final class Upper {
    private Upper() {}

    /** No cave of this tier (but an entrance) comes within this many blocks of the map's ground: terrain.rs's COVER. */
    public static final double COVER = 12.0;
    /** The lowest floor this tier cuts (a little over the tier line: the band under it is the deep tier's to share). */
    public static final double FLOOR_MIN = Caves.UPPER_FULL + 2.0;

    /** How a span changes the blocks it covers. */
    public enum Mode {
        /** Ground (and ore) cut to the material (air, or a fluid); air and fluids left as they are. */
        CUT,
        /** Air filled with the material (rubble, a fluid): what a cut left open. */
        FILL,
        /** Ground (not ore) lined with the material: a tube's basalt, a funnel's turf. */
        LINE,
        /** Air walled with the material: around a flooded passage, so its water stays in. */
        SEAL
    }

    /** What a span is made of: a block ({@link Type#BLOCK}, {@code name}), or a mix chosen block by block. */
    public record Mat(Type type, String name) {
        public enum Type {
            BLOCK,
            /** A lava tube's wall: basalt, smooth basalt, blackstone. */
            TUBE_WALL,
            /** A lava tube's floor: basalt with magma blocks. */
            TUBE_FLOOR,
            /** A collapse's rubble: basalt and tuff (a tube's). */
            TUBE_RUBBLE,
            /** The country's stone and gravel (a hall's or a sinkhole's). */
            RUBBLE,
            /** A great ice cavern's sheath: packed ice and blue ice in level bands and broad masses, its rock showing. */
            ICE_WALL,
            /** Its pillars and icicles: packed ice banded with blue ice. */
            ICE_PILLAR,
            /** Its frozen falls: packed ice and blue ice in long vertical runs down the wall. */
            FROZEN_FALL,
            /** A desert cave's walls and roof: sandstone in level bands, smooth and cut, a chiseled block here and there. */
            SAND_WALL,
            /** The same under badlands: red sandstone and the terracotta's bands, as the mesas' faces have them. */
            RED_WALL,
            /** An oasis pool's bed: sand, clay and mud. */
            POOL_BED
        }

        public static Mat of(String block) {
            return new Mat(Type.BLOCK, block);
        }

        public static final Mat TUBE_WALL = new Mat(Type.TUBE_WALL, null);
        public static final Mat TUBE_FLOOR = new Mat(Type.TUBE_FLOOR, null);
        public static final Mat TUBE_RUBBLE = new Mat(Type.TUBE_RUBBLE, null);
        public static final Mat RUBBLE = new Mat(Type.RUBBLE, null);
        public static final Mat ICE_WALL = new Mat(Type.ICE_WALL, null);
        public static final Mat ICE_PILLAR = new Mat(Type.ICE_PILLAR, null);
        public static final Mat FROZEN_FALL = new Mat(Type.FROZEN_FALL, null);
        public static final Mat SAND_WALL = new Mat(Type.SAND_WALL, null);
        public static final Mat RED_WALL = new Mat(Type.RED_WALL, null);
        public static final Mat POOL_BED = new Mat(Type.POOL_BED, null);

        /** Whether this is the plain block {@code b}. */
        public boolean is(String b) {
            return type == Type.BLOCK && name.equals(b);
        }

        private static final String[] BANDS = {
            "minecraft:terracotta",
            "minecraft:orange_terracotta",
            "minecraft:red_sandstone",
            "minecraft:yellow_terracotta",
            "minecraft:brown_terracotta",
            "minecraft:red_terracotta",
            "minecraft:white_terracotta",
            "minecraft:light_gray_terracotta",
        };

        public String block(long seed, int x, int y, int z) {
            switch (type) {
                case BLOCK:
                    return name;
                case TUBE_WALL: {
                    double v = hash(seed, x, y, z);
                    return v < 0.55 ? "minecraft:basalt" : v < 0.85 ? "minecraft:smooth_basalt" : "minecraft:blackstone";
                }
                case TUBE_FLOOR: {
                    double v = hash(seed, x, y, z);
                    return v < 0.12 ? "minecraft:magma_block" : v < 0.2 ? "minecraft:blackstone" : "minecraft:basalt";
                }
                case TUBE_RUBBLE: {
                    double v = hash(seed, x, y, z);
                    return v < 0.5 ? "minecraft:basalt" : v < 0.8 ? "minecraft:tuff" : "minecraft:blackstone";
                }
                case ICE_WALL: {
                    double fx = x, fy = y, fz = z;
                    double mass = Ops.perlin(seed ^ 0x1CE6L, fx / 15.0 + fy / 31.0, fz / 15.0 - fy / 27.0);
                    if (mass < -0.42) return "minecraft:stone";
                    double band = Math.sin(fy / 2.6 + 2.4 * Ops.perlin(seed ^ 0x1CE7L, fx / 23.0, fz / 23.0));
                    // (packed ice and blue ice only: plain ice melts by the light of a torch)
                    return band > 0.5 ? "minecraft:blue_ice" : "minecraft:packed_ice";
                }
                case ICE_PILLAR: {
                    double band = Math.sin((double) y / 3.1 + 1.5 * Ops.perlin(seed ^ 0x1CE8L, (double) x / 9.0, (double) z / 9.0));
                    return band > 0.55 ? "minecraft:blue_ice" : "minecraft:packed_ice";
                }
                case FROZEN_FALL: {
                    double run = Ops.perlin(seed ^ 0x1CE9L, ((double) x + (double) z) / 2.5, (double) y / 18.0);
                    return run > 0.25 ? "minecraft:blue_ice" : "minecraft:packed_ice";
                }
                case SAND_WALL: {
                    double band = Math.sin((double) y / 1.7 + 1.8 * Ops.perlin(seed ^ 0xDE01L, (double) x / 31.0, (double) z / 31.0));
                    double v = hash(seed, x, y, z);
                    if (v < 0.004) return "minecraft:chiseled_sandstone";
                    if (band > 0.55) return "minecraft:smooth_sandstone";
                    if (band < -0.85) return "minecraft:cut_sandstone";
                    return "minecraft:sandstone";
                }
                case RED_WALL: {
                    double warp = 2.5 * Ops.perlin(seed ^ 0xDE02L, (double) x / 47.0, (double) z / 47.0);
                    long i = (long) Math.floor(((double) y + warp) / 2.0);
                    return BANDS[(int) (unit(seed, i, 0, 0xDE03L) * (double) BANDS.length)];
                }
                case POOL_BED: {
                    double v = hash(seed, x, y, z);
                    return v < 0.5 ? "minecraft:sand" : v < 0.8 ? "minecraft:clay" : "minecraft:mud";
                }
                case RUBBLE: {
                    double v = hash(seed, x, y, z);
                    return v < 0.45 ? "minecraft:cobblestone" : v < 0.75 ? "minecraft:gravel" : v < 0.9 ? "minecraft:andesite" : "minecraft:mossy_cobblestone";
                }
                default:
                    throw new IllegalStateException();
            }
        }
    }

    /** A run of blocks in one column: y from {@code lo} up to under {@code hi}. */
    public record Span(int lo, int hi, Mode mode, Mat mat, Kind kind) {
        /** Rust {@code Span::new}: lo rounded, hi floored; null where nothing is left. */
        public static Span of(double lo, double hi, Mode mode, Mat mat, Kind kind) {
            int l = (int) Ops.round(lo), h = (int) Math.floor(hi);
            return h > l ? new Span(l, h, mode, mat, kind) : null;
        }

        public Span withLo(int l) {
            return new Span(l, hi, mode, mat, kind);
        }

        public Span withHi(int h) {
            return new Span(lo, h, mode, mat, kind);
        }
    }

    /** {@code out.extend(Span::new(..))}. */
    static void add(List<Span> out, double lo, double hi, Mode mode, Mat mat, Kind kind) {
        Span s = Span.of(lo, hi, mode, mat, kind);
        if (s != null) out.add(s);
    }

    public static final Mat AIR = Mat.of("minecraft:air");
    public static final Mat WATER = Mat.of("minecraft:water");
    public static final Mat LAVA = Mat.of("minecraft:lava");
    public static final Mat STONE = Mat.of("minecraft:stone");

    /**
     * How far over the map's ground a way in from the sky (a skylight, a sinkhole) is cut (blocks): the engine's
     * surface is interpolated from a 4-block lattice, and on a steep cone stands up to 8 over the map's ground. (A cut
     * takes only solid blocks, so it stops at the sky.)
     */
    public static final double OVERCUT = 12.0;

    /** A uniform 0..1 from the seed, a block and nothing else. */
    public static double hash(long seed, int x, int y, int z) {
        return (double) (Ops.mix4(seed ^ 0xCA7E5000L, x, y, z) >>> 11) / (double) (1L << 53);
    }

    /** A uniform 0..1 from the seed, a cell and a salt. */
    public static double unit(long seed, long i, long j, long salt) {
        return (double) (Ops.mix4(seed ^ 0xCA7E5001L, i, j, salt) >>> 11) / (double) (1L << 53);
    }

    /**
     * The temperature code (the biome source reads it as a biome, as it does Ranges' own: ecology.rs {@code code},
     * terrain.rs {@code own_biomes}) that selects the sulfur caves: past every palette code, inside the field's range.
     */
    public static final float SULFUR_CODE = 7.5f;

    /** The cave biomes the tier chooses, and their codes. */
    public static List<Biome.Named> caveBiomes() {
        List<Biome.Named> out = new ArrayList<>();
        if (Caves.on("upper")) out.add(new Biome.Named("minecraft:sulfur_caves", SULFUR_CODE));
        return out;
    }

    /**
     * The heights an ice cavern holds in column x z (its air and a few blocks of its shell), if one is there: the cells
     * the biome pass (caves/biome.rs) makes ranges:ice_caves. {lo, hi}, or null. Cached a chunk at a time; off when
     * the tier is.
     */
    public static int[] iceCavernBand(World world, int x, int z, Column c) {
        if (!Caves.on("upper") || World.readingOnly()) return null;
        return Cavern.band(world, x, z);
    }

    /** A cave biome band: its code, and the y it holds from and to (Rust {@code (f32, i32, i32)}). */
    public record CaveBiome(float code, int lo, int hi) {}

    private static final class Near {
        long seed;
        int i = Integer.MIN_VALUE, j;
        boolean near;
    }

    private static final ThreadLocal<Near> NEAR = ThreadLocal.withInitial(Near::new);

    /**
     * The cave biome under column x z ({@code c}), if the tier chooses one: the sulfur caves under a geothermal site's
     * patch (features-geothermal.md's "prefer sites over sulfur caves"), from the tier line up to 20 under the
     * ground. Null for None.
     */
    public static CaveBiome caveBiome(World world, int x, int z, Column c) {
        // (not on the pack's reader, World::read_if_built: Big Skies' climate read wants the land's climate, as before
        // the caves, and on a cold thread the sites' choice would cost a tick)
        if (!Caves.on("upper") || World.readingOnly()) return null;
        // under a volcano's cone, no cave biome at all (no lush or dripstone caves in it): plains' code, a biome with
        // vanilla's plain ores and no cave decoration, from the tier line up under the surface's biome
        if (volcanoSolid(c) > 0.25) {
            float plains = Ecology.code(Ecology.B.PLAINS.ordinal());
            return new CaveBiome(plains, (int) Caves.UPPER_FULL - 8, (int) c.ground - (int) Ecology.SURFACE_DEPTH);
        }
        long seed = world.seed();
        // (a chunk at a time: whether any site's patch could reach it at all)
        Near n = NEAR.get();
        boolean near;
        if (n.seed == seed && n.i == (x >> 4) && n.j == (z >> 4)) {
            near = n.near;
        } else {
            near = Caves.inputs().geothermalNear(world, (x & ~15) + 8, (z & ~15) + 8);
            n.seed = seed;
            n.i = x >> 4;
            n.j = z >> 4;
            n.near = near;
        }
        if (!near) return null;
        return Caves.inputs().geothermalIn(world, x, z) ? new CaveBiome(SULFUR_CODE, (int) Caves.UPPER_FULL - 8, (int) c.ground - 20) : null;
    }

    /**
     * How much a column lies in a volcano's cone, for vanilla's caves (terrain.rs {@code Field::Cover}, {@code Throat},
     * {@code Solid}): 1 over the cone, faded out over its foot (0.72 to 0.97 of its reach), 0 off it or with the tier
     * off. Vanilla's big, noodle and entrance caves are shut where it is 1, and its carvers' tunnels filled in the
     * cone's core.
     */
    public static double volcanoSolid(Column c) {
        if (c.peak != 2 || !Caves.on("upper")) return 0.0;
        return 1.0 - Ops.smooth(0.72, 0.97, (double) c.volcano.t());
    }

    /** The shapes about one chunk (and the margin they reach in from), worked out once. */
    public static final class Prep {
        public final Tubes.Near tubes;
        public final Sea.Near sea;
        public final Halls.Near halls;
        public final Karst.Near karst;
        public final Cavern.Near caverns;
        public final Desert.Near desert;

        public Prep(World world, int x0, int z0) {
            tubes = Tubes.near(world, x0, z0);
            sea = Sea.near(world, x0, z0);
            halls = Halls.near(world, x0, z0);
            karst = Karst.near(world, x0, z0);
            caverns = Cavern.near(world, x0, z0);
            desert = Desert.near(world, x0, z0);
        }

        /** The spans of column x z ({@code c} its map column), in the order they apply. */
        public void column(World world, int x, int z, Column c, List<Span> out) {
            Karst.column(world, karst, x, z, c, out);
            Halls.column(world, halls, x, z, c, out);
            Tubes.column(world, tubes, x, z, c, out);
            Sea.column(world, sea, x, z, c, out);
            Cavern.column(world, caverns, x, z, c, out);
            Desert.column(world, desert, x, z, c, out);
        }
    }

    private static final class Preps {
        final long[] seeds = new long[64];
        final int[] xs = new int[64], zs = new int[64];
        final Prep[] preps = new Prep[64];
        int n;
    }

    /** The preview's preps, a chunk each (a section or a slice asks the same chunks column after column). */
    private static final ThreadLocal<Preps> PREPS = ThreadLocal.withInitial(Preps::new);

    private static Prep prepFor(World world, int x, int z) {
        long seed = world.seed();
        int kx = x & ~15, kz = z & ~15;
        Preps p = PREPS.get();
        for (int i = 0; i < p.n; i++) {
            if (p.seeds[i] == seed && p.xs[i] == kx && p.zs[i] == kz) return p.preps[i];
        }
        Prep made = new Prep(world, kx, kz);
        if (p.n >= 64) {
            System.arraycopy(p.seeds, 1, p.seeds, 0, 63);
            System.arraycopy(p.xs, 1, p.xs, 0, 63);
            System.arraycopy(p.zs, 1, p.zs, 0, 63);
            System.arraycopy(p.preps, 1, p.preps, 0, 63);
            p.n = 63;
        }
        p.seeds[p.n] = seed;
        p.xs[p.n] = kx;
        p.zs[p.n] = kz;
        p.preps[p.n] = made;
        p.n++;
        return made;
    }

    /** Forgets this thread's preps (a check that swaps the inputs between runs). */
    public static void forget() {
        PREPS.get().n = 0;
        java.util.Arrays.fill(PREPS.get().preps, null);
        NEAR.get().i = Integer.MIN_VALUE;
        Cavern.forget();
        Desert.forget();
        Sea.forget();
        Table.forget();
        Tubes.forget();
    }

    /** The spans of column x z, for the preview and the tests (the chunk fill works them out a chunk at a time). */
    public static List<Span> column(World world, int x, int z) {
        Column c = Caves.column(world, x, z);
        List<Span> out = new ArrayList<>();
        prepFor(world, x, z).column(world, x, z, c, out);
        return out;
    }

    /**
     * Whether column x z is one of the tier's ways in from the sky (a skylight, a sinkhole's throat): its cut air
     * reaches the ground. Ranges' detail leaves these open (detail.rs {@code plug_shafts} fills vanilla's narrow deep
     * shafts).
     */
    public static boolean entrance(World world, int x, int z) {
        if (!Caves.on("upper")) return false;
        int top = (int) Math.ceil(Caves.column(world, x, z).ground) - 1;
        for (Span s : column(world, x, z)) {
            if (s.mode() == Mode.CUT && s.hi() >= top) return true;
        }
        return false;
    }

    /**
     * What the tier makes of the blocks of column x z from y0 up to under y1, in solid ground (the preview: no vanilla
     * caves), and their kinds: as the fill applies the spans (cuts, fills, linings; seals change only air, which solid
     * ground isn't), and the tier's own air under the lake's level water. Null entries where it leaves the ground.
     */
    public static Caves.Block[] columnBlocks(World world, int x, int z, int y0, int y1) {
        List<Span> spans = column(world, x, z);
        Caves.Block[] got = new Caves.Block[Math.max(y1 - y0, 0)];
        if (spans.isEmpty()) return got;
        long seed = world.seed();
        for (Mode mode : new Mode[] {Mode.CUT, Mode.FILL, Mode.LINE}) {
            for (Span s : spans) {
                if (s.mode() != mode) continue;
                for (int y = Math.max(s.lo(), y0); y < Math.min(s.hi(), y1); y++) {
                    Caves.Block g = got[y - y0];
                    boolean open = g != null && g.block().equals("minecraft:air");
                    boolean here = switch (mode) {
                        case CUT, LINE -> g == null;
                        case FILL -> open;
                        case SEAL -> false;
                    };
                    if (here) got[y - y0] = new Caves.Block(s.mat().block(seed, x, y, z), s.kind());
                }
            }
        }
        // the water table, as the fill has it: the run of the tier's own air at the lake's level, if its floor lies
        // within LAKE_DEPTH under it
        int level = Table.lakeLevel(world, x, z);
        if (level != Table.NONE && level >= y0 && level < y1) {
            int at = level - y0;
            if (openTable(got[at])) {
                int f = at;
                while (f > 0 && openTable(got[f - 1])) f--;
                if (f > 0 && level - (y0 + f) < Table.LAKE_DEPTH && (double) (y0 + f) >= FLOOR_MIN) {
                    for (int k = f; k <= at; k++) got[k] = new Caves.Block("minecraft:water", Kind.TABLE);
                }
            }
        }
        return got;
    }

    private static boolean openTable(Caves.Block g) {
        return g != null && g.block().equals("minecraft:air") && g.kind() != Kind.TUBE;
    }

    /** What the tier makes of block x y z in solid ground (the preview: no vanilla caves), and its kind. */
    public static Caves.Block block(World world, int x, int y, int z) {
        return columnBlocks(world, x, z, y, y + 1)[0];
    }

    /** One column's spans in the fill (Rust's {@code (i32, i32, Vec<Span>)}). */
    private record Spans(int x, int z, List<Span> spans) {}

    /** The tier's blocks in a chunk as it is generated. */
    public static void fill(World world, Chunk chunk) {
        long seed = world.seed();
        Prep prep = new Prep(world, chunk.x0, chunk.z0);
        solidifyCones(world, chunk);
        List<Spans> columns = new ArrayList<>();
        // which columns hold a tube (the water table keeps out of them: no water by a tube's lava)
        boolean[] tube = new boolean[256];
        for (int dz = 0; dz < 16; dz++) {
            for (int dx = 0; dx < 16; dx++) {
                int x = chunk.x0 + dx, z = chunk.z0 + dz;
                Column c = Caves.column(world, x, z);
                List<Span> spans = new ArrayList<>();
                prep.column(world, x, z, c, spans);
                if (spans.isEmpty()) continue;
                boolean t = false;
                for (Span s : spans) t |= s.kind() == Kind.TUBE;
                tube[dz * 16 + dx] = t;
                columns.add(new Spans(x, z, spans));
            }
        }
        // every cut first, against the chunk's own water (so a cut never opens beside the aquifers' water or lava, and
        // the tier's own water, set after, doesn't stop its cuts); then the fills, linings and seals
        for (Spans s : columns) apply(seed, chunk, s.x, s.z, s.spans, CUTS);
        // the joins with vanilla's caves rounded (Blend)
        List<int[]> cuts = new ArrayList<>();
        for (Spans s : columns) {
            int lo = Integer.MAX_VALUE, hi = Integer.MIN_VALUE;
            boolean any = false;
            for (Span sp : s.spans) {
                if (sp.mode() != Mode.CUT) continue;
                any = true;
                lo = Math.min(lo, sp.lo());
                hi = Math.max(hi, sp.hi());
            }
            if (any) cuts.add(new int[] {s.x, s.z, lo, hi});
        }
        // (not by a column the tier fills with water or lava, or seals: its fluid comes after)
        boolean[] wet = new boolean[256];
        for (Spans s : columns) {
            for (Span sp : s.spans) {
                if (sp.mode() == Mode.SEAL || (sp.mode() == Mode.FILL && (sp.mat().equals(WATER) || sp.mat().equals(LAVA)))) {
                    wet[(s.z - chunk.z0) * 16 + (s.x - chunk.x0)] = true;
                    break;
                }
            }
        }
        Blend.round(chunk, cuts, wet, (x, z) -> (int) Caves.column(world, x, z).ground);
        for (Spans s : columns) apply(seed, chunk, s.x, s.z, s.spans, REST);
        Table.fill(world, chunk, tube);
    }

    private static final Mode[] CUTS = {Mode.CUT};
    private static final Mode[] REST = {Mode.FILL, Mode.LINE, Mode.SEAL};

    /**
     * Vanilla's carver tunnels in a volcano's core (its noise caves are shut there by the density): filled with the
     * country rock from its surface's top 4 down to y 1, so the cone is solid but for the tier's tubes, cut after.
     */
    private static void solidifyCones(World world, Chunk chunk) {
        for (int dz = 0; dz < 16; dz++) {
            for (int dx = 0; dx < 16; dx++) {
                int x = chunk.x0 + dx, z = chunk.z0 + dz;
                Column c = Caves.column(world, x, z);
                // (not under the sea or a stream: their water is the surface there)
                if (volcanoSolid(c) < 0.97 || c.volcano.crater() || c.water > Column.DRY || c.ground < 66.0f) continue;
                // the engine's own surface: the first block down that isn't open
                int top = (int) Math.ceil(c.ground) + (int) OVERCUT;
                while (top > 1) {
                    Cell k = chunk.look.at(x, top, z);
                    if (k != Cell.AIR && k != Cell.OTHER) break;
                    top--;
                }
                for (int y = 1; y < top - 4; y++) {
                    Cell k = chunk.look.at(x, y, z);
                    if ((k == Cell.AIR || k == Cell.WATER || k == Cell.LAVA) && !chunk.inStructure(x, y, z)) {
                        chunk.set.set(x, y, z, y < 4 ? "minecraft:deepslate" : "minecraft:stone");
                    }
                }
            }
        }
    }

    private static boolean wetCell(Cell c) {
        return c == Cell.WATER || c == Cell.LAVA;
    }

    /**
     * Applies a column's spans of the given modes, in that order. A cut leaves a block whose side (in the chunk) or
     * top touches water or lava: it would open the fluid to the air.
     */
    public static void apply(long seed, Chunk chunk, int x, int z, List<Span> spans, Mode[] modes) {
        int cx0 = chunk.x0, cz0 = chunk.z0;
        for (Mode mode : modes) {
            for (Span s : spans) {
                if (s.mode() != mode) continue;
                int hi = Math.min(s.hi(), chunk.maxY);
                for (int y = Math.max(s.lo(), chunk.minY + 1); y < hi; y++) {
                    Cell cell = chunk.look.at(x, y, z);
                    boolean change;
                    switch (mode) {
                        case CUT -> {
                            // (and the surface's snow and ice over a sinkhole's throat or a skylight on a snowy peak:
                            // the glaciers come later, at decoration)
                            boolean cuttable = cell == Cell.SOLID || cell == Cell.ORE
                                    || (cell == Cell.ICE && (s.kind() == Kind.KARST || s.kind() == Kind.TUBE));
                            change = cuttable
                                    && !((inside(cx0, cz0, x + 1, z) && wetCell(chunk.look.at(x + 1, y, z)))
                                            || (inside(cx0, cz0, x - 1, z) && wetCell(chunk.look.at(x - 1, y, z)))
                                            || (inside(cx0, cz0, x, z + 1) && wetCell(chunk.look.at(x, y, z + 1)))
                                            || (inside(cx0, cz0, x, z - 1) && wetCell(chunk.look.at(x, y, z - 1)))
                                            || (inside(cx0, cz0, x, z) && wetCell(chunk.look.at(x, y + 1, z))));
                        }
                        case FILL, SEAL -> change = cell == Cell.AIR;
                        default -> change = cell == Cell.SOLID;
                    }
                    if (change && !chunk.inStructure(x, y, z)) chunk.set.set(x, y, z, s.mat().block(seed, x, y, z));
                }
            }
        }
    }

    private static boolean inside(int x0, int z0, int x, int z) {
        return x >= x0 && x < x0 + 16 && z >= z0 && z < z0 + 16;
    }

    /**
     * The tier's decoration in the chunk at x0 z0: the glacier caves and the cold country's ice (the glaciers are built
     * at the local step, before this), the karst's dripstone and flowstone, and the palettes' fade into vanilla's caves.
     */
    public static void decorate(World world, int x0, int z0, Look look, List<Placed> plan) {
        Springs.decorate(world, x0, z0, look, plan);
        Ice.decorate(world, x0, z0, look, plan);
        Karst.decorate(world, x0, z0, look, plan);
        Cavern.decorate(world, x0, z0, look, plan);
        Desert.decorate(world, x0, z0, look, plan);
        Blend.decorate(world, x0, z0, look, plan);
        Support.decorate(world, x0, z0, look, plan);
    }

    /** The tier's cave volumes within r blocks of x z. */
    public static List<Site> sitesNear(World world, int x, int z, int r) {
        List<Site> out = new ArrayList<>();
        Tubes.sitesNear(world, x, z, r, out);
        Halls.sitesNear(world, x, z, r, out);
        Karst.sitesNear(world, x, z, r, out);
        Sea.sitesNear(world, x, z, r, out);
        Cavern.sitesNear(world, x, z, r, out);
        Desert.sitesNear(world, x, z, r, out);
        return out;
    }

    /** The tier's lakes, falls and openings about column x z. */
    public static void sense(World world, int x, int z, Sense sense) {
        int r = Caves.SENSE_REACH;
        Tubes.sense(world, x, z, r, sense);
        Karst.sense(world, x, z, r, sense);
        Sea.sense(world, x, z, r, sense);
        Springs.sense(world, x, z, r, sense);
        Cavern.sense(world, x, z, r, sense);
        Desert.sense(world, x, z, r, sense);
    }
}
