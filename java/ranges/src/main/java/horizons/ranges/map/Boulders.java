package horizons.ranges.map;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;

/**
 * Boulders that read at walking scale (port of continents/boulders.rs; docs/small-scale.md item 1), built at
 * decoration ({@link Detail}).
 *
 * <ul>
 *   <li>Strews: on a BOULDER_CELL grid each cell holds a few boulders or none, by a strew field, the country and the
 *       landforms' boulder fields, tors and erratics ({@code Landform.scatter}) which gather more about them.
 *   <li>Erratics: on an ERRATIC_CELL grid, now and then a lone big boulder on open ground, of a rock foreign to the
 *       country about it, perched a little so its foot is undercut, moss on its top where the climate is wet enough.
 *   <li>Each is a lumpy ellipsoid on a random heading, sunk into the ground; its rock by region and climate, weathered
 *       to cobblestone in patches, mossy on its wet (north) side and top where it is humid.
 * </ul>
 *
 * Every boulder comes from the map alone, so each chunk builds the same boulder's own part of it.
 */
public final class Boulders {
    private Boulders() {}

    /** The strews' grid and the erratics' (blocks). */
    public static final int BOULDER_CELL = 20;
    public static final int ERRATIC_CELL = 64;
    /** No boulder reaches further than this from its middle (blocks). */
    public static final double MAX_REACH = 8.0;
    /** Boulders a strew cell holds, expected: STREW0 everywhere the country allows, up to STREW0 + STREW1 in a strew. */
    static final double STREW0 = 0.22, STREW1 = 1.7;
    /** The strew field's period (blocks). */
    static final double STREW_PERIOD = 230.0;
    /** The share of erratic cells with an erratic, on open ground in full. */
    static final double ERRATIC_CHANCE = 0.6;

    private static final double TAU = 2.0 * Math.PI;

    /**
     * One boulder: its middle (x z), the map's ground there, its body's middle (y), its radii along and across its
     * heading and up, its heading, its rock and its weathered rock, how mossy it is, and whether it is an erratic.
     * Immutable once made.
     */
    public static final class Boulder {
        public final double x, z, base, cy;
        public final double[] r;
        public final double[] dir;
        public final long seed;
        public final String rock, weathered;
        public final double moss;
        public final boolean erratic;

        Boulder(double x, double z, double base, double cy, double[] r, double[] dir, long seed, String rock, String weathered,
                double moss, boolean erratic) {
            this.x = x;
            this.z = z;
            this.base = base;
            this.cy = cy;
            this.r = r;
            this.dir = dir;
            this.seed = seed;
            this.rock = rock;
            this.weathered = weathered;
            this.moss = moss;
            this.erratic = erratic;
        }

        /** How far its body reaches from its middle (blocks). */
        public double reach() {
            return Math.max(r[0], r[1]) * 1.25;
        }

        /** How high it stands over the map's ground at its middle (blocks). */
        public double height() {
            return cy + r[2] - base;
        }

        /** Its body over block column x z: {bottom, top}, absolute heights; null off it. */
        public double[] span(double x, double z) {
            double[] s = new double[2];
            return spanInto(x, z, s) ? s : null;
        }

        /** {@link #span} into `out`; false off it. */
        boolean spanInto(double px, double pz, double[] out) {
            double dx = px - x, dz = pz - z;
            double u = dx * dir[0] + dz * dir[1], v = -dx * dir[1] + dz * dir[0];
            // lumps: the outline and the top bulge and dip by a noise on the boulder's own surface
            double lump = 0.22 * Ops.perlin(seed, u / 1.9 + 7.3, v / 1.9 - 2.1);
            double a = u / r[0], b = v / r[1];
            double d2 = a * a + b * b;
            double k = 1.0 + lump;
            if (d2 >= k * k) return false;
            double h = r[2] * Math.sqrt(1.0 - d2 / (k * k)) * (1.0 + 0.5 * lump);
            // (a flatter underside: it rests on its broad side)
            out[0] = cy - 0.7 * h;
            out[1] = cy + h;
            return true;
        }

        /** The block at x y z of its body (`top`: the column's highest block). */
        public String block(int x, int y, int z, boolean top) {
            double fx = x, fy = y, fz = z;
            double patch = Ops.perlin(seed ^ 0x5EEDL, fx / 2.6 + fy * 0.37, fz / 2.6 - fy * 0.29);
            // the wet side: north of its middle, and its top
            double north = (this.z - fz - 0.5) / Math.max(r[1], r[0]);
            double wet = moss * ((top ? 0.8 : 0.0) + Ops.clamp(north, 0.0, 1.0) + 0.15);
            if (wet > 0.45 && patch > 0.35 - 0.5 * wet) return "minecraft:mossy_cobblestone";
            if (patch < -0.3) return weathered;
            return rock;
        }

        /** Whether moss carpet lies on its top at x z. */
        public boolean carpet(int x, int z) {
            return moss > 0.55 && Ops.perlin(seed ^ 0xCA4EL, x / 2.2, z / 2.2) > 0.5 - 0.6 * moss;
        }
    }

    /** A uniform 0..1 from the seed, a cell and a salt. */
    static double unit(long seed, long i, long j, long salt) {
        return (double) (Ops.mix4(seed ^ 0xB01DE5L, i, j, salt) >>> 11) / (double) (1L << 53);
    }

    /** Rust's {@code f64 as u64}: saturating, NaN and negatives 0. */
    static long u64(double v) {
        if (!(v > 0.0)) return 0L;
        if (v >= 18446744073709551616.0) return -1L;
        if (v < 9223372036854775808.0) return (long) v;
        return ((long) (v - 9223372036854775808.0)) ^ Long.MIN_VALUE;
    }

    private static boolean has(String n, String... words) {
        for (String w : words) if (n.contains(w)) return true;
        return false;
    }

    /** How much a biome holds boulders (0 none: wetlands, shores, the sea). */
    static double country(String name) {
        String n = name;
        while (n.startsWith("minecraft:")) n = n.substring(10);
        while (n.startsWith("ranges:")) n = n.substring(7);
        if (has(n, "swamp", "mangrove", "beach", "river", "ocean", "mushroom", "shore")) return 0.0;
        if (has(n, "plains", "meadow", "grove", "snowy_slopes", "windswept", "tundra", "stony")) return 1.0;
        if (n.contains("taiga")) return 0.8;
        if (n.contains("savanna")) return 0.5;
        if (n.contains("jungle") || n.contains("bamboo")) return 0.22;
        if (n.contains("desert") || n.contains("badlands")) return 0.28;
        // the woods (forest, birch, dark, cherry, pale garden) and the rest
        return 0.55;
    }

    private static final String[][] TEMPERATE = {
        {"minecraft:stone", "minecraft:cobblestone"},
        {"minecraft:andesite", "minecraft:cobblestone"},
        {"minecraft:granite", "minecraft:cobblestone"},
        {"minecraft:tuff", "minecraft:cobblestone"},
        {"minecraft:diorite", "minecraft:cobblestone"},
    };
    private static final String[][] COLD = {
        {"minecraft:stone", "minecraft:cobblestone"},
        {"minecraft:andesite", "minecraft:cobblestone"},
        {"minecraft:deepslate", "minecraft:cobbled_deepslate"},
        {"minecraft:granite", "minecraft:cobblestone"},
        {"minecraft:diorite", "minecraft:cobblestone"},
    };
    private static final String[][] DRY_ROCK = {
        {"minecraft:sandstone", "minecraft:smooth_sandstone"},
        {"minecraft:granite", "minecraft:cobblestone"},
        {"minecraft:sandstone", "minecraft:sandstone"},
    };
    private static final String[][] VOLCANIC = {
        {"minecraft:basalt", "minecraft:smooth_basalt"},
        {"minecraft:tuff", "minecraft:cobbled_deepslate"},
        {"minecraft:smooth_basalt", "minecraft:basalt"},
    };

    /**
     * The rock of the country at a map point (an index into a suite by a slow region field), and its weathered rock:
     * {rock, weathered} (a shared array: never change it); `foreign`: an erratic's, another of the suite.
     */
    public static String[] rock(World world, Column c, double px, double pz, boolean foreign) {
        String[][] suite = Landform.volcanic(world.seed(), px, pz, c.temperature) ? VOLCANIC
                : Ecology.arid(c) ? DRY_ROCK : Ecology.klass(c) <= 1 ? COLD : TEMPERATE;
        double region = 0.5 + 0.5 * Ops.clamp(Ops.fbm(world.seed() ^ 0xB0C4L, px, pz, 1700.0, 2), -1.0, 1.0);
        int len = suite.length;
        int i = (int) Math.min(u64(region * len), len - 1);
        if (foreign) {
            long h = Ops.mix3(world.seed(), u64(px), u64(pz));
            i = (int) ((i + 1 + Long.remainderUnsigned(h, len - 1)) % len);
        }
        return suite[i];
    }

    private static boolean wet(Column c) {
        return c.water > Column.DRY || c.ground < Ecology.SEA + 1.0f;
    }

    private static final double[][] SIDES = {{1.0, 0.0}, {-1.0, 0.0}, {0.0, 1.0}, {0.0, -1.0}};

    /**
     * Whether a boulder of this reach may lie at block x z, and the map's column there (null if not): dry land clear of
     * the water and the sea, not steep, its rim's ground within its reach of its middle's, off a geothermal patch.
     */
    static Column groundOk(World world, double x, double z, double reach, float steep) {
        Column c = world.cachedColumn((int) x, (int) z);
        // (none on a tropical island, nor on a volcano's cone)
        if (wet(c) || c.isle || c.peak == 2 || c.slope > steep || c.toWater < reach + 2.0 || c.toSea < reach + 4.0) return null;
        for (double[] d : SIDES) {
            Column e = world.cachedColumn((int) (x + d[0] * reach), (int) (z + d[1] * reach));
            if (wet(e) || (double) Math.abs(e.ground - c.ground) > Math.max(reach, 2.0)) return null;
        }
        if (Detail.geoNear(world, (int) x, (int) z) && Geothermal.at(world, (int) x, (int) z) != null
                || Glaciers.ice(world, (int) x, (int) z).t() > 0.0) return null;
        return c;
    }

    /** The boulders of strew cell i j (erratic: of erratic cell i j). */
    static List<Boulder> make(World world, boolean erratic, long i, long j) {
        long seed = world.seed();
        double size = erratic ? ERRATIC_CELL : BOULDER_CELL;
        long salt = erratic ? 0xE4A7L : 0xB0L;
        double cx = (i + 0.5) * size, cz = (j + 0.5) * size;
        Ecology.Stand st = Ecology.stand(world, (int) cx, (int) cz);
        List<Boulder> out = new ArrayList<>();
        if (st.biome < 0) return out;
        double w = country(Ecology.NAMES[st.biome]);
        if (w <= 0.0) return out;
        double[] p = world.mapPoint((int) cx, (int) cz);
        double px = p[0], pz = p[1];
        if (erratic) {
            // a lone big one, on open ground (out of the groves)
            double open = 1.0 - st.grove;
            if (unit(seed, i, j, salt) > ERRATIC_CHANCE * w * open) return out;
            double x = (i + 0.2 + 0.6 * unit(seed, i, j, salt + 1)) * size;
            double z = (j + 0.2 + 0.6 * unit(seed, i, j, salt + 2)) * size;
            double ry = 3.0 + 1.8 * unit(seed, i, j, salt + 3);
            double rx = ry * (1.05 + 0.5 * unit(seed, i, j, salt + 4));
            double rz = rx * (0.65 + 0.3 * unit(seed, i, j, salt + 5));
            double reach = Math.max(rx, rz) * 1.25;
            Column c = groundOk(world, x, z, reach, 0.45f);
            if (c == null) return out;
            String[] rw = rock(world, c, px, pz, true);
            out.add(boulder(world, c, x, z, new double[] {rx, rz, ry}, 0.15 + 0.25 * unit(seed, i, j, salt + 6), rw[0], rw[1], true,
                    Ops.mix4(seed, i, j, salt)));
            return out;
        }
        // a strew: the field, the country, and more about the landforms' boulder fields, tors and erratics
        double strew = Ops.smooth(-0.12, 0.38, Ops.fbm(seed ^ 0xB057L, cx, cz, STREW_PERIOD, 2));
        double gather = Landform.scatter(world, px, pz);
        double cold = st.snowy || Ecology.klass(world.cachedColumn((int) cx, (int) cz)) <= 1 ? 1.25 : 1.0;
        double expect = w * cold * (STREW0 + STREW1 * strew) * (1.0 + 2.0 * gather) * (1.0 - 0.45 * st.grove);
        long n = (long) Math.floor(expect + unit(seed, i, j, salt));
        for (long k = 0; k < Math.min(n, 5); k++) {
            long s = salt + 16 * (k + 1);
            double x = (i + unit(seed, i, j, s)) * size;
            double z = (j + unit(seed, i, j, s + 1)) * size;
            // most small, a few big: the vertical radius from 0.75 to 3.35
            double sizeK = Math.pow(unit(seed, i, j, s + 2), 1.3);
            double ry = 0.75 + 2.6 * sizeK;
            double rx = ry * (1.1 + 0.6 * unit(seed, i, j, s + 3));
            double rz = rx * (0.6 + 0.4 * unit(seed, i, j, s + 4));
            double reach = Math.max(rx, rz) * 1.25;
            Column c = groundOk(world, x, z, reach, 0.65f);
            if (c == null) continue;
            String[] rw = rock(world, c, px, pz, false);
            // sunk: from half its height to nearly none (the big ones less), but standing a block and a bit out
            double sink = Ops.max((-0.5 + 0.45 * unit(seed, i, j, s + 5)) * (1.0 - 0.5 * sizeK), 1.3 / ry - 1.0);
            out.add(boulder(world, c, x, z, new double[] {rx, rz, ry}, sink, rw[0], rw[1], false, Ops.mix4(seed, i, j, s)));
        }
        return out;
    }

    private static Boulder boulder(World world, Column c, double x, double z, double[] r, double sink, String rock,
            String weathered, boolean erratic, long seed) {
        double a = (double) (seed >>> 20) / (double) (1L << 44) * TAU;
        double base = c.ground;
        // moss: the wet and temperate (none in the dry nor the frozen), more in the woods
        int cls = Ecology.klass(c);
        double moss = Ecology.arid(c) || cls == 0 ? 0.0
                : Ops.smooth(-0.15, 0.35, c.humidity) * (cls == 1 ? 0.6 : 1.0)
                        + 0.25 * (double) Ecology.stand(world, (int) x, (int) z).grove;
        return new Boulder(x, z, base, base + sink * r[2], r, new double[] {RustTrig.cos(a), RustTrig.sin(a)}, seed, rock, weathered,
                moss, erratic);
    }

    private record CellKey(long seed, boolean erratic, long i, long j) {}

    private static final ThreadLocal<HashMap<CellKey, List<Boulder>>> CELLS = ThreadLocal.withInitial(HashMap::new);

    static List<Boulder> cell(World world, boolean erratic, long i, long j) {
        CellKey key = new CellKey(world.seed(), erratic, i, j);
        HashMap<CellKey, List<Boulder>> m = CELLS.get();
        List<Boulder> v = m.get(key);
        if (v != null) return v;
        v = make(world, erratic, i, j);
        if (m.size() > 20_000) m.clear();
        m.put(key, v);
        return v;
    }

    /** The boulders reaching into the block square x0..=x1, z0..=z1. */
    public static List<Boulder> near(World world, int x0, int z0, int x1, int z1) {
        List<Boulder> out = new ArrayList<>();
        for (int pass = 0; pass < 2; pass++) {
            boolean erratic = pass == 1;
            int size = erratic ? ERRATIC_CELL : BOULDER_CELL;
            int m = (int) MAX_REACH + 1;
            for (int j = Math.floorDiv(z0 - m, size); j <= Math.floorDiv(z1 + m, size); j++)
                for (int i = Math.floorDiv(x0 - m, size); i <= Math.floorDiv(x1 + m, size); i++)
                    for (Boulder b : cell(world, erratic, i, j)) {
                        double r = b.reach();
                        if (b.x + r >= x0 && b.x - r <= x1 + 1 && b.z + r >= z0 && b.z - r <= z1 + 1) out.add(b);
                    }
        }
        return out;
    }

    /**
     * The blocks of the boulders in the chunk whose corner is x0 z0, given each column's ground (the top solid block's
     * y; NONE where the column is water) and whether a block is open (air or a plant).
     */
    public static void build(World world, int x0, int z0, Detail.Ground ground, Detail.Test open, List<Placed> out) {
        List<Boulder> boulders = near(world, x0, z0, x0 + 15, z0 + 15);
        if (boulders.isEmpty()) return;
        double[] s = new double[2];
        for (int lz = 0; lz < 16; lz++)
            for (int lx = 0; lx < 16; lx++) {
                int x = x0 + lx, z = z0 + lz;
                double fx = x + 0.5, fz = z + 0.5;
                // the highest of the boulders over the column decides its blocks (where two meet, they merge; the last
                // of equals, as Rust's max_by)
                Boulder b = null;
                double top = 0.0, bottom = 0.0;
                for (Boulder q : boulders) {
                    if (!q.spanInto(fx, fz, s)) continue;
                    if (b == null || Double.compare(s[1], top) >= 0) {
                        b = q;
                        top = s[1];
                        bottom = s[0];
                    }
                }
                if (b == null) continue;
                int g = ground.at(x, z);
                if (g == Detail.NONE) continue;
                int hi = (int) Math.floor(top - 0.5);
                if (hi <= g) continue;
                // an erratic perches: under its rim, where its underside stands clear of the ground, a gap
                int lo = b.erratic && bottom > g + 1.5 ? (int) Math.floor(bottom + 0.5) : g + 1;
                if (lo > hi) continue;
                for (int y = lo; y <= hi; y++) {
                    if (!open.at(x, y, z)) break;
                    out.add(new Placed(x, y, z, b.block(x, y, z, y == hi)));
                }
                if (b.carpet(x, z) && open.at(x, hi + 1, z)) out.add(new Placed(x, hi + 1, z, "minecraft:moss_carpet"));
            }
    }
}
