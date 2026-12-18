package horizons.ranges.map.caves;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ecology;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.deep.Region;
import horizons.ranges.map.caves.upper.Desert;
import horizons.ranges.map.caves.upper.Upper;
import java.util.ArrayList;
import java.util.List;

/**
 * Port of continents/caves/biome.rs: the caves' biomes, the cells each cave region and cavern owns, as the biome
 * source sees them. Every cave region is a biome in its own cells: the map's temperature field reads a <i>code</i>
 * there (as for Ranges' surface biomes, Ecology), and the biome source has an entry at each code (terrain.rs
 * {@code own_biomes}). Vanilla's lush, dripstone and deep dark caves can't lie in a cell a region owns.
 *
 * <p>The bands come in an order, the first holding a y winning: the upper tier's ice caverns, its oases and desert
 * caves, its sulfur caves (and the plain band under a volcano's cone), then the deep regions.
 */
public final class Biome {
    private Biome() {}

    /** The biomes' codes: past every palette code and the sulfur caves' (7.5), inside the field's range (to 8). */
    public static final float ICE_CODE = 7.55f;
    public static final float LUSH_CODE = 7.6f;
    public static final float CRYSTAL_CODE = 7.65f;
    public static final float MUSHROOM_CODE = 7.7f;
    public static final float COPPER_CODE = 7.75f;
    /** The upper tier's desert caves and oases (upper/desert.rs). */
    public static final float DESERT_CODE = 7.8f;
    public static final float OASIS_CODE = 7.85f;

    /** A biome the caves choose, and its code (Rust {@code (&'static str, f32)}). */
    public record Named(String name, float code) {}

    /** The deep regions' biomes, by kind. */
    public static Named deepBiome(Region.Style style) {
        return switch (style) {
            case LUSH -> new Named("minecraft:lush_caves", LUSH_CODE);
            case CRYSTAL -> new Named("ranges:crystal_caves", CRYSTAL_CODE);
            case MUSHROOM -> new Named("ranges:mushroom_caves", MUSHROOM_CODE);
            case COPPER -> new Named("ranges:copper_caves", COPPER_CODE);
        };
    }

    /** The upper tier's ice caverns' biome. */
    public static final Named ICE = new Named("ranges:ice_caves", ICE_CODE);
    /** The upper tier's desert caves' biomes: its galleries' and dune chambers' level under the province, and its oases. */
    public static final Named DESERT = new Named("ranges:desert_caves", DESERT_CODE);
    public static final Named OASIS = new Named("ranges:oasis_caves", OASIS_CODE);

    /** The cave biomes the caves choose, and their codes (for the biome source: terrain.rs {@code own_biomes}). */
    public static List<Named> caveBiomes() {
        List<Named> out = new ArrayList<>(Upper.caveBiomes());
        if (Caves.on("upper")) {
            out.add(ICE);
            out.add(DESERT);
            out.add(OASIS);
        }
        if (Caves.on("deep")) {
            for (Region.Style s : new Region.Style[] {Region.Style.LUSH, Region.Style.CRYSTAL, Region.Style.MUSHROOM, Region.Style.COPPER}) {
                out.add(deepBiome(s));
            }
        }
        return out;
    }

    /** A column's cave biome bands: (code, lowest y, highest y), the first holding a y winning. Immutable once made. */
    public static final class Bands {
        int n;
        final float[] code = new float[4];
        final int[] lo = new int[4];
        final int[] hi = new int[4];

        public static final Bands EMPTY = new Bands();

        void push(float c, int l, int h) {
            if (n < code.length && l <= h) {
                code[n] = c;
                lo[n] = l;
                hi[n] = h;
                n++;
            }
        }

        /**
         * The code at block y of column {@code c}, if a band holds it (never within the surface biome's reach); NaN for
         * None.
         */
        public float code(Column c, int y) {
            if ((float) y >= c.ground - Ecology.SURFACE_DEPTH) return Float.NaN;
            for (int i = 0; i < n; i++) {
                if (y >= lo[i] && y <= hi[i]) return code[i];
            }
            return Float.NaN;
        }

        public boolean isEmpty() {
            return n == 0;
        }

        /** How many bands (for the checks). */
        public int size() {
            return n;
        }

        /** Band i: {code bits as float, lo, hi} (for the checks). */
        public float bandCode(int i) {
            return code[i];
        }

        public int bandLo(int i) {
            return lo[i];
        }

        public int bandHi(int i) {
            return hi[i];
        }
    }

    private static final class Last {
        long seed;
        int x, z;
        Bands bands;
    }

    private static final ThreadLocal<Last> LAST = ThreadLocal.withInitial(Last::new);

    /**
     * The cave biome bands under column x z ({@code c}). Kept for the last column asked: the biome source asks a
     * column's ys one at a time.
     */
    public static Bands bands(World world, int x, int z, Column c) {
        // (not on the pack's reader, World::read_if_built: Big Skies' climate read wants the land's climate, and on a
        // cold thread the regions' choice would cost a tick)
        if (World.readingOnly()) return Bands.EMPTY;
        Last last = LAST.get();
        long seed = world.seed();
        if (last.bands != null && last.seed == seed && last.x == x && last.z == z) return last.bands;
        Bands out = bandsOf(world, x, z, c, true, true, true, true);
        last.seed = seed;
        last.x = x;
        last.z = z;
        last.bands = out;
        return out;
    }

    /**
     * The bands under column x z of only the kinds asked: the ice caverns', the desert caves' and oases', the sulfur
     * caves' (and the plain band under a volcano's cone), the deep regions'. All four are {@link #bands}; fewer are a
     * cheap first look for {@code /locate} (whose answer the full bands then decide), not cached and not read
     * on the pack's reader.
     */
    public static Bands bandsOf(World world, int x, int z, Column c, boolean ice, boolean desert, boolean upper, boolean deep) {
        Bands out = new Bands();
        if (World.readingOnly()) return out;
        if (Caves.on("upper")) {
            if (ice) {
                int[] band = iceBand(world, x, z, c);
                if (band != null) out.push(ICE_CODE, band[0], band[1]);
            }
            if (desert) {
                int[][] bands = Desert.bands(world, x, z, c);
                if (bands[0] != null) out.push(OASIS_CODE, bands[0][0], bands[0][1]);
                if (bands[1] != null) out.push(DESERT_CODE, bands[1][0], bands[1][1]);
            }
            if (upper) {
                Upper.CaveBiome band = Upper.caveBiome(world, x, z, c);
                if (band != null) out.push(band.code(), band.lo(), band.hi());
            }
        }
        if (deep && Caves.on("deep")) {
            Region.Band band = Region.biomeBand(world, x, z);
            if (band != null) out.push(deepBiome(band.style()).code(), band.lo(), band.hi());
        }
        return out;
    }

    /** Forgets the last column's bands (a check that swaps the inputs between runs). */
    public static void forget() {
        LAST.get().bands = null;
    }

    /** The ice caverns' band under a column (the upper tier's: its floor less 2 up to its roof and 3 over). */
    private static int[] iceBand(World world, int x, int z, Column c) {
        return Upper.iceCavernBand(world, x, z, c);
    }
}
