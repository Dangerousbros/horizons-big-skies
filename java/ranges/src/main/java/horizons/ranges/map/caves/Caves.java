package horizons.ranges.map.caves;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ecology;
import horizons.ranges.map.Glaciers;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Peaks;
import horizons.ranges.map.Placed;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.deep.Deep;
import horizons.ranges.map.caves.upper.Upper;
import java.util.ArrayList;
import java.util.List;

/**
 * Port of continents/caves/mod.rs: the caves Ranges adds under its land, in two tiers (docs/caves-upper.md):
 * <ul>
 *   <li>the <b>upper</b> tier ({@code upper/}): natural caves shaped by the land over them (karst, lava tubes, ice
 *       caves, sea caves, halls, a water table), from the surface down to {@link #UPPER_FULL};
 *   <li>the <b>deep</b> tier ({@code deep/}): the fantasy caves, at full strength under {@link #DEEP_FULL}.
 * </ul>
 * Between the two a smoothstep hands over ({@link #tierWeight}). This is the one registration point both tiers share:
 * the chunk fill ({@link #fillChunk}, after vanilla's noise, aquifers, surface and carvers and before any feature), the
 * decoration pass ({@link #decorate}, the placed feature {@code ranges:ground/caves}), what each tier occupies
 * ({@link #sitesNear}), the preview's view of a block ({@link #block}), and what Horizon Wilds hears and sees
 * ({@link #sense}).
 */
public final class Caves {
    private Caves() {}

    /** The upper tier is at full strength at and above this y; the deep tier at and below DEEP_FULL. */
    public static final double UPPER_FULL = 8.0;
    public static final double DEEP_FULL = -8.0;

    /**
     * How much each tier holds at height y: {upper, deep}, summing to 1, a smoothstep across UPPER_FULL..DEEP_FULL.
     * (The same everywhere: the deepslate line stays vanilla's y 0..8.)
     */
    public static double[] tierWeight(double y) {
        double upper = Ops.smooth(DEEP_FULL, UPPER_FULL, y);
        return new double[] {upper, 1.0 - upper};
    }

    // ---- RANGES_CAVES ------------------------------------------------------------------------------------------

    private static volatile String off;

    private static String off() {
        String o = off;
        if (o == null) {
            String v = System.getProperty("ranges.caves");
            if (v == null) v = System.getenv("RANGES_CAVES");
            o = v == null ? "" : v.trim();
            off = o;
        }
        return o;
    }

    /**
     * {@code RANGES_CAVES=off} (both tiers), {@code upper} or {@code deep} (that tier alone, a comma list): for the
     * measures. Read once (the system property {@code ranges.caves} first, then the environment).
     */
    public static boolean on(String tier) {
        String o = off();
        if (o.equals("off")) return false;
        for (String t : o.split(",", -1)) if (t.trim().equals(tier)) return false;
        return true;
    }

    /** Sets what {@link #on} reads (RANGES_CAVES's value), for the parity checks and the measures; null reads it again. */
    public static void setOff(String value) {
        off = value == null ? null : value.trim();
    }

    // ---- what a cave is ----------------------------------------------------------------------------------------

    /**
     * What a cave is, for the preview's colours and for Wilds (Rust's {@code Kind}, whose {@code Deep(u8)} carries the
     * deep tier's own numbering: {@link #deep(int)}). Instances are shared, so {@code ==} compares them.
     */
    public static final class Kind {
        /** 0 None, 1 Vanilla, 2 Karst, 3 Tube, 4 Ice, 5 Sea, 6 Hall, 7 Table, 8 Desert, 9 Deep. */
        public final int tag;
        /** The deep tier's number (Deep only; 0 otherwise). */
        public final int deep;
        private final String name;

        private Kind(int tag, int deep, String name) {
            this.tag = tag;
            this.deep = deep;
            this.name = name;
        }

        public static final Kind NONE = new Kind(0, 0, "None");
        /** Vanilla's own caves (lidded, flooded or dried, iced). */
        public static final Kind VANILLA = new Kind(1, 0, "Vanilla");
        public static final Kind KARST = new Kind(2, 0, "Karst");
        public static final Kind TUBE = new Kind(3, 0, "Tube");
        public static final Kind ICE = new Kind(4, 0, "Ice");
        public static final Kind SEA = new Kind(5, 0, "Sea");
        public static final Kind HALL = new Kind(6, 0, "Hall");
        /** Water the water table set (upper tier). */
        public static final Kind TABLE = new Kind(7, 0, "Table");
        /** The upper tier's desert caves: sandy galleries, dune chambers, cactus pits, oases. */
        public static final Kind DESERT = new Kind(8, 0, "Desert");
        public static final int DEEP_TAG = 9;
        private static final Kind[] DEEPS = new Kind[256];

        static {
            for (int i = 0; i < 256; i++) DEEPS[i] = new Kind(DEEP_TAG, i, "Deep(" + i + ")");
        }

        /** The deep tier's kind n (Rust {@code Kind::Deep(n)}, n a u8). */
        public static Kind deep(int n) {
            return DEEPS[n & 0xFF];
        }

        public boolean isDeep() {
            return tag == DEEP_TAG;
        }

        @Override
        public String toString() {
            return name;
        }
    }

    /** The deep tier's kind n (Rust {@code Kind::Deep(n)}). */
    public static Kind deep(int n) {
        return Kind.deep(n);
    }

    /** What a block in the chunk is, as far as the caves care. */
    public enum Cell {
        AIR,
        WATER,
        LAVA,
        /** Stone, deepslate and the other ground blocks a cave may cut, or line. */
        SOLID,
        /** An ore (or a vein's raw block): a cave may cut it, but never lines it over. */
        ORE,
        /** Ice, packed ice, blue ice, snow blocks (a glacier's). */
        ICE,
        /** Anything else (a structure's block, a plant): left as it is. */
        OTHER
    }

    /** What a block's name is to the caves (the name only: no {@code [properties]}). */
    public static Cell cell(String name) {
        String n = name;
        while (n.startsWith("minecraft:")) n = n.substring(10);
        switch (n) {
            case "air", "cave_air", "void_air", "" -> {
                return Cell.AIR;
            }
            case "water", "bubble_column" -> {
                return Cell.WATER;
            }
            case "lava" -> {
                return Cell.LAVA;
            }
            case "ice", "packed_ice", "blue_ice", "snow_block" -> {
                return Cell.ICE;
            }
            default -> {}
        }
        if (n.endsWith("_ore") || n.startsWith("raw_") && n.endsWith("_block")) return Cell.ORE;
        switch (n) {
            case "stone", "deepslate", "granite", "diorite", "andesite", "tuff", "calcite", "dirt", "gravel", "sand",
                    "sandstone", "clay", "coarse_dirt", "grass_block", "podzol", "mud", "basalt", "smooth_basalt",
                    "blackstone", "terracotta", "red_sand", "red_sandstone", "dripstone_block", "moss_block",
                    "rooted_dirt", "smooth_sandstone", "cobbled_deepslate" -> {
                return Cell.SOLID;
            }
            default -> {}
        }
        return n.endsWith("_terracotta") ? Cell.SOLID : Cell.OTHER;
    }

    /** The chunk's blocks as the caves read them (Rust's {@code look: &mut dyn FnMut([i32; 3]) -> Cell}). */
    @FunctionalInterface
    public interface Look {
        Cell at(int x, int y, int z);
    }

    /** Sets a block (a vanilla block state, {@code name[prop=value,...]}). */
    @FunctionalInterface
    public interface Set {
        void set(int x, int y, int z, String block);
    }

    /** Marks a fluid block for an update once the chunk is in place (water that should pour: a spring, a fall). */
    @FunctionalInterface
    public interface Pour {
        void pour(int x, int y, int z);
    }

    /** One chunk being generated, as the caves see it: its blocks to read and set, and what they must leave alone. */
    public static final class Chunk {
        public final int x0, z0, minY, maxY;
        public final Look look;
        public final Set set;
        public final Pour pour;
        /**
         * The structures reaching into the chunk (inclusive boxes): no cave cuts into them. Six ints a box: min x y z,
         * max x y z (Rust {@code &[([i32; 3], [i32; 3])]}).
         */
        public final int[] boxes;

        public Chunk(int x0, int z0, int minY, int maxY, Look look, Set set, Pour pour, int[] boxes) {
            this.x0 = x0;
            this.z0 = z0;
            this.minY = minY;
            this.maxY = maxY;
            this.look = look;
            this.set = set;
            this.pour = pour;
            this.boxes = boxes == null ? new int[0] : boxes;
        }

        /** Whether a block lies in a structure's box. */
        public boolean inStructure(int x, int y, int z) {
            int[] b = boxes;
            for (int i = 0; i + 5 < b.length; i += 6) {
                if (x >= b[i] && x <= b[i + 3] && y >= b[i + 1] && y <= b[i + 4] && z >= b[i + 2] && z <= b[i + 5]) {
                    return true;
                }
            }
            return false;
        }
    }

    /** The caves' blocks in a chunk as it is generated (terrain.rs {@code fill_proto}): the upper tier, then the deep. */
    public static void fillChunk(World world, Chunk chunk) {
        if (on("upper")) Upper.fill(world, chunk);
        if (on("deep")) Deep.fill(world, chunk);
    }

    /**
     * The caves' decoration in the chunk at x0 z0, once the chunk's terrain is finished (the placed feature
     * {@code ranges:ground/caves}, in the underground decoration step): things that sit on finished walls.
     */
    public static List<Placed> decorate(World world, int x0, int z0, Look look) {
        List<Placed> plan = new ArrayList<>();
        if (on("upper")) Upper.decorate(world, x0, z0, look, plan);
        if (on("deep")) Deep.decorate(world, x0, z0, look, plan);
        return plan;
    }

    /** A volume a tier's cave occupies (inclusive box), so the other tier (or another mod) can keep out of it. */
    public record Site(Kind kind, int minX, int minY, int minZ, int maxX, int maxY, int maxZ) {}

    /** Both tiers' cave volumes within r blocks of x z. */
    public static List<Site> sitesNear(World world, int x, int z, int r) {
        List<Site> out = Upper.sitesNear(world, x, z, r);
        out.addAll(Deep.sitesNear(world, x, z, r));
        return out;
    }

    /** A block the caves make, and its kind (Rust {@code (&'static str, Kind)}). */
    public record Block(String block, Kind kind) {}

    /**
     * What the caves make of block x y z in solid ground, for the preview (no engine: the caves on the map's own
     * ground, without vanilla's): the block and its kind, null where the caves leave the ground as it is.
     */
    public static Block block(World world, int x, int y, int z) {
        double[] w = tierWeight(y);
        Block upper = w[0] > 0.0 && on("upper") ? Upper.block(world, x, y, z) : null;
        if (upper != null) return upper;
        if (!(w[1] > 0.0 && on("deep"))) return null;
        Deep.Block d = Deep.block(world, x, y, z);
        return d == null ? null : new Block(d.block(), d.kind());
    }

    /** Still cave water near a place: its middle (y the water's top) and reach (blocks). */
    public record Lake(float x, float y, float z, float reach) {}

    /** Water pouring underground (a spring, a fall in the water table): its top and drop (blocks). */
    public record Fall(float x, float y, float z, float drop) {}

    /** An opening to the sky: middle, size (blocks) and the way it faces (unit: up for a skylight). */
    public record Opening(float x, float y, float z, float size, float fx, float fy, float fz) {}

    /** A point on a running cave water's course: the water top's middle, the channel's width, the current's speed. */
    public record River(float x, float y, float z, float width, float speed) {}

    /**
     * What Horizon Wilds needs of the caves about a place (senses.rs {@code Senses::cave}), from either tier, at every
     * depth (the place is a column; Wilds picks by the player's height, and asks sitesNear what kind of cave it is in).
     */
    public static final class Sense {
        /** Still cave water near the place. */
        public final List<Lake> lakes = new ArrayList<>();
        /** Water pouring underground (a spring, a fall in the water table). */
        public final List<Fall> falls = new ArrayList<>();
        /** Openings to the sky (a cave mouth, a skylight, a glacier portal). */
        public final List<Opening> openings = new ArrayList<>();
        /** Running cave water (a deep river's channel): points along its course every RIVER_STEP blocks. */
        public final List<River> rivers = new ArrayList<>();
    }

    /** How far apart Sense.rivers gives a river's course points (blocks). */
    public static final double RIVER_STEP = 4.0;

    /** How far round a column sense looks (blocks). */
    public static final int SENSE_REACH = 48;

    /** The caves' sense about column x z. */
    public static Sense sense(World world, int x, int z) {
        Sense s = new Sense();
        if (on("upper")) Upper.sense(world, x, z, s);
        if (on("deep")) Deep.sense(world, x, z, s);
        return s;
    }

    // ---- what the caves read from other areas ------------------------------------------------------------------

    /**
     * What the caves read from outside their own files: the map's columns and the few answers of other areas (the
     * surface biome, the glaciers' ice, the volcanoes, the geothermal sites). The game reads them straight
     * ({@link #DIRECT}, what the parity check CavesUpperCheck runs too); a check may swap in recorded answers to bisect a
     * difference. Not a Rust item: Rust calls these directly.
     */
    public interface Inputs {
        Column column(World world, int x, int z);

        /** ecology.rs {@code surface}: the surface biome's index, -1 for None. */
        int surface(World world, int x, int z, Column c);

        /** glaciers.rs {@code ice}: {thickness, 1 if a valley glacier's else 0}. */
        double[] ice(World world, int x, int z);

        /** peaks.rs {@code volcanoes_in_cell}. */
        List<Peaks.Peak> volcanoesInCell(World world, double px, double pz);

        /** Whether any geothermal site lies near the chunk holding x z (upper/mod.rs {@code cave_biome}'s NEAR). */
        boolean geothermalNear(World world, int x, int z);

        /** Whether any geothermal site's patch reaches x z (reach under 1.15: upper/mod.rs {@code cave_biome}). */
        boolean geothermalIn(World world, int x, int z);
    }

    /** The inputs as the game reads them. */
    public static final Inputs DIRECT = new Inputs() {
        @Override
        public Column column(World world, int x, int z) {
            return world.cachedColumn(x, z);
        }

        @Override
        public int surface(World world, int x, int z, Column c) {
            return Ecology.surface(world, x, z, c);
        }

        @Override
        public double[] ice(World world, int x, int z) {
            Glaciers.Ice ice = Glaciers.ice(world, x, z);
            return new double[] {ice.t(), ice.valley() ? 1.0 : 0.0};
        }

        @Override
        public List<Peaks.Peak> volcanoesInCell(World world, double px, double pz) {
            return Peaks.volcanoesInCell(world, px, pz);
        }

        @Override
        public boolean geothermalNear(World world, int x, int z) {
            return !horizons.ranges.map.Geothermal.sitesNear(world, x, z).isEmpty();
        }

        @Override
        public boolean geothermalIn(World world, int x, int z) {
            long seed = world.seed();
            double fx = x, fz = z;
            for (horizons.ranges.map.Geothermal.Site s : horizons.ranges.map.Geothermal.sitesNear(world, x, z)) {
                if (horizons.ranges.map.Geothermal.reach(seed, s, fx, fz) < 1.15) return true;
            }
            return false;
        }
    };

    private static Inputs inputs = DIRECT;

    /** The inputs the caves read: {@link #DIRECT} but in a parity check. */
    public static Inputs inputs() {
        return inputs;
    }

    /** Swaps the inputs (the parity checks only; null puts the game's back). Not thread-safe: set before a run. */
    public static void setInputs(Inputs in) {
        inputs = in == null ? DIRECT : in;
    }

    /**
     * Forgets every cache the caves keep (their shapes, worked out from the inputs): for a check that swaps the inputs
     * between runs. The game never calls it.
     */
    public static void forget() {
        Upper.forget();
        Biome.forget();
    }

    /** {@code world.cached_column(x, z)}, through {@link #inputs()}: shared, never change it. */
    public static Column column(World world, int x, int z) {
        return inputs.column(world, x, z);
    }
}
