package horizons.ranges.map;

import java.util.ArrayList;
import java.util.List;

/**
 * Shattered summits (port of continents/summits.rs; docs/small-scale.md item 3), built at decoration
 * ({@link Detail}): the flattish high tops (60+ over the sea, within TOP0 blocks of the highest ground about them, not
 * steep) broken by the frost.
 *
 * <ul>
 *   <li>A blockfield: the top's ground turned to rubble in patches several blocks across (gravel, weathered rock or
 *       rock), and on its bare rock, out of the woods, frost-split blocks in low slabs, one or two high; thickest where a
 *       slow field (FIELD) runs high.
 *   <li>Small tors: in a TOR_CELL cell, on a top, a stack of corestones, each layer narrower and shifted a little.
 *   <li>Snow patches: snow lying flush in the ground in drifts on the shaded slopes and higher tops near the snow line.
 * </ul>
 *
 * Java differs from Horizon here (RC1): Rust picked each column's rubble, block and snow on its own, a salt and pepper
 * of single blocks; Java draws them from slow noise masks cleaned of lone blocks.
 */
public final class Summits {
    private Summits() {}

    /** A top: within TOP0 blocks of the highest ground on rings TOP1 and TOP2 blocks round, slope under TOP3. */
    static final double TOP0 = 3.0, TOP1 = 10.0, TOP2 = 22.0;
    static final float TOP3 = 0.45f;
    /** The blockfield's slow field: its period, where it begins and where it is in full. */
    static final double FIELD0 = 110.0, FIELD1 = -0.35, FIELD2 = 0.25;
    static final int TOR_CELL = 40;
    /** A tor: its radius from TOR0 to TOR1, its layers from TOR2 to TOR3. */
    static final double TOR0 = 2.2, TOR1 = 4.2;
    static final int TOR2 = 3, TOR3 = 6;

    private static final double FRAC_PI_4 = Math.PI / 4.0;
    private static final double[] RINGS = {TOP1, TOP2};

    /** How much a column is a high top (0 to 1; 0 for none). */
    public static double top(World world, int x, int z, Column c) {
        // (nor a volcano's cone: its own rock, peaks.rs)
        if (c.ground < Ecology.SEA + 60.0f || c.water > Column.DRY || c.peak == 2 || c.slope > TOP3) return 0.0;
        double g = c.ground;
        double hi = g;
        for (double r : RINGS) {
            for (int k = 0; k < 8; k++) {
                double a = k * FRAC_PI_4;
                hi = Ops.max(hi, world.cachedColumn(x + (int) Ops.round(r * RustTrig.cos(a)), z + (int) Ops.round(r * RustTrig.sin(a))).ground);
            }
            if (hi - g > TOP0) return 0.0;
        }
        return Ops.smooth(TOP0, 0.8, hi - g) * Ops.smooth(TOP3, 0.15, c.slope);
    }

    /** The blockfield's strength at a column (0 to 1). */
    static double field(World world, int x, int z) {
        return Ops.smooth(FIELD1, FIELD2, Ops.fbm(world.seed() ^ 0xF205L, x, z, FIELD0, 2));
    }

    static double hash(long seed, int x, int z, long salt) {
        return (double) (Ops.mix4(seed ^ 0x5417L, x, z, salt) >>> 11) / (double) (1L << 53);
    }

    /** A tor of cell i j: its middle, radius, layers and seed. */
    private record Tor(double x, double z, double r, int layers, long seed) {
        /** The layers standing over column x z. */
        int height(int px, int pz) {
            int h = 0;
            for (int i = 0; i < layers; i++) {
                long s = Ops.mix(seed, i);
                double ox = (double) ((s >>> 8) % 3) - 1.0, oz = (double) ((s >>> 16) % 3) - 1.0;
                double ri = r * (1.0 - 0.13 * i) * (0.85 + 0.3 * (double) ((s >>> 24) % 100) / 100.0);
                double d = Ops.hypot(px + 0.5 - x - 0.5 * ox, pz + 0.5 - z - 0.5 * oz);
                if (d < ri) h = i + 1;
                else break;
            }
            return h;
        }
    }

    private static Tor tor(World world, int i, int j) {
        long seed = world.seed();
        if (hash(seed, i, j, 1) > 0.55) return null;
        double x = (double) (i * TOR_CELL) + (double) TOR_CELL * (0.2 + 0.6 * hash(seed, i, j, 2));
        double z = (double) (j * TOR_CELL) + (double) TOR_CELL * (0.2 + 0.6 * hash(seed, i, j, 3));
        Column c = world.cachedColumn((int) x, (int) z);
        if (top(world, (int) x, (int) z, c) < 0.5 || field(world, (int) x, (int) z) < 0.2) return null;
        double r = TOR0 + (TOR1 - TOR0) * hash(seed, i, j, 4);
        int layers = TOR2 + (int) ((double) (TOR3 - TOR2 + 1) * hash(seed, i, j, 5));
        return new Tor(x, z, r, Math.min(layers, TOR3), Ops.mix4(seed, i, j, 0x704L));
    }

    private static final int[][] MAYBE = {{8, 8}, {-8, -8}, {24, -8}, {-8, 24}, {24, 24}};

    /** Whether a chunk may hold a top (its middle and corners well up). */
    private static boolean maybe(World world, int x0, int z0) {
        for (int[] d : MAYBE) if (world.cachedColumn(x0 + d[0], z0 + d[1]).ground > Ecology.SEA + 52.0f) return true;
        return false;
    }

    // ---- the blockfield, its frost-split slabs and its snow: patches, never a block-by-block pick (Java's own, RC1) ----
    //
    // Each is a mask of slow noise, cleaned of lone blocks: a column takes it only where two of its four neighbours
    // take it too, and a lone gap in it is filled. So the rubble lies in patches several blocks across, each of one
    // stuff; the snow lies in the shade and higher up in drifts; the frost-split blocks stand in low slabs on the bare
    // rock, out of the woods.

    /** The rubble's patches: their scale, the small wobble on their edges, the scale of the stuff they are made of. */
    static final double PATCH0 = 8.0, PATCH1 = 2.8, PATCH2 = 13.0;
    /** Rubble where the patch noise is over COVER0 - COVER1 * the blockfield's strength. */
    static final double COVER0 = 0.6, COVER1 = 1.0;
    /** The frost-split slabs: their scale, where they begin (less the strength's share), their 2-high cores. */
    static final double FROST0 = 4.5, FROST1 = 0.62, FROST2 = 0.2, FROST3 = 0.82;
    /** The snow patches' scale and threshold. */
    static final double DRIFT0 = 22.0, DRIFT1 = 0.65;

    /** The rubble's stuff: none, gravel, the weathered rock, the rock. */
    static final int NONE = 0, GRAVEL = 1, WEATHERED = 2, ROCK = 3;

    /** What a column of a top would hold before its neighbours are asked. */
    private record Raw(double k, double kf, int cover, boolean snow, boolean frost, boolean core) {
        static final Raw OFF = new Raw(0.0, 0.0, NONE, false, false, false);
    }

    private static Raw raw(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        double k = top(world, x, z, c);
        if (k <= 0.0) return Raw.OFF;
        long seed = world.seed();
        double kf = k * field(world, x, z);
        // the rubble: patches where the field is strong, of gravel, weathered rock or rock by a slower noise
        int cover = NONE;
        double a = Ops.perlin(seed ^ 0x5A71L, x / PATCH0, z / PATCH0) + 0.35 * Ops.perlin(seed ^ 0x5A72L, x / PATCH1, z / PATCH1);
        if (kf > 0.0 && a > COVER0 - COVER1 * kf) {
            double b = Ops.perlin(seed ^ 0x5A73L, x / PATCH2, z / PATCH2);
            cover = b < -0.15 ? GRAVEL : b < 0.2 ? WEATHERED : ROCK;
        }
        // snow lying late: higher up toward the snow line, in the shade of a north-facing slope, in drifts
        double line = Surface.snowLine(c.temperature);
        double shade = Ops.max(-(double) (float) RustTrig.sin(c.aspect), 0.0) * Ops.min(c.slope, 0.4) / 0.4;
        double high = Ops.smooth(line - 45.0, line - 5.0, c.ground);
        boolean snow = c.ground > line - 45.0
                && Ops.fbm(seed ^ 0x5A7CL, x, z, DRIFT0, 2) + 0.5 * shade + 0.35 * high > DRIFT1;
        // frost-split blocks: low slabs on the bare rock (not on gravel, not in a wood)
        boolean frost = false, core = false;
        if (cover >= WEATHERED && !snow) {
            Ecology.Stand st = Ecology.stand(world, x, z);
            if (st.grove < 0.3f && st.edge < 0.3f) {
                double f = Ops.perlin(seed ^ 0x5A75L, x / FROST0, z / FROST0);
                frost = f > FROST1 - FROST2 * kf;
                core = f > FROST3 - FROST2 * kf;
            }
        }
        return new Raw(k, kf, cover, snow, frost, core);
    }

    /** A column's ground's lot: its rubble's stuff, whether snow lies on it, how high its frost-split blocks stand. */
    private record Lot(int cover, boolean snow, int frost) {}

    /** The lot of a column from its own raw and its four neighbours' (e w s n), cleaned of lone blocks and lone gaps. */
    private static Lot lot(Raw m, Raw e, Raw w, Raw s, Raw n) {
        Raw[] nb = {e, w, s, n};
        int snowN = 0, coverN = 0, frostN = 0;
        for (Raw r : nb) {
            if (r.snow) snowN++;
            if (r.cover != NONE) coverN++;
            if (r.frost) frostN++;
        }
        boolean snow = m.snow ? snowN >= 2 : snowN >= 3 && m.k > 0.0;
        if (snow) return new Lot(NONE, true, 0);
        int cover = m.cover;
        if (cover != NONE && coverN < 2) cover = NONE;
        else if (cover == NONE && coverN >= 3 && m.kf > 0.0) {
            // (a lone gap in a patch: the stuff most of its neighbours are of)
            int[] count = new int[4];
            for (Raw r : nb) count[r.cover]++;
            cover = count[ROCK] >= count[WEATHERED] && count[ROCK] >= count[GRAVEL] ? ROCK
                    : count[WEATHERED] >= count[GRAVEL] ? WEATHERED : GRAVEL;
        }
        int frost = m.frost && frostN >= 2 ? (m.core && frostN == 4 ? 2 : 1) : 0;
        return new Lot(cover, false, frost);
    }

    /** The height the summit's detail adds over the ground at a column (for the measures). */
    public static double height(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        double k = top(world, x, z, c);
        if (k <= 0.0) return 0.0;
        int i = Math.floorDiv(x, TOR_CELL), j = Math.floorDiv(z, TOR_CELL);
        int h = 0;
        for (int b = j - 1; b <= j + 1; b++)
            for (int a = i - 1; a <= i + 1; a++) {
                Tor t = tor(world, a, b);
                if (t != null) h = Math.max(h, t.height(x, z));
            }
        if (h == 0) h = lot(raw(world, x, z), raw(world, x + 1, z), raw(world, x - 1, z), raw(world, x, z + 1), raw(world, x, z - 1)).frost;
        return h;
    }

    /** A tor's block: its rock, weathered in patches over its faces. */
    private static String torBlock(long seed, int x, int y, int z, String rock, String weathered) {
        return Ops.perlin(seed ^ 0x5A76L, x / 2.6 + y * 0.37, z / 2.6 - y * 0.29) < -0.25 ? weathered : rock;
    }

    /** The summits' blocks in the chunk at x0 z0: `ground` (a column's ground's top block), `open` (a block is air or
     * a plant). */
    public static void build(World world, int x0, int z0, Detail.Ground ground, Detail.Test open, List<Placed> out) {
        if (!maybe(world, x0, z0)) return;
        long seed = world.seed();
        int i0 = Math.floorDiv(x0 - 8, TOR_CELL), j0 = Math.floorDiv(z0 - 8, TOR_CELL);
        int i1 = Math.floorDiv(x0 + 23, TOR_CELL), j1 = Math.floorDiv(z0 + 23, TOR_CELL);
        List<Tor> tors = new ArrayList<>();
        for (int j = j0; j <= j1; j++)
            for (int i = i0; i <= i1; i++) {
                Tor t = tor(world, i, j);
                if (t != null) tors.add(t);
            }
        // each column's raw lot, the chunk and a block round it
        Raw[] raws = new Raw[18 * 18];
        boolean any = false;
        for (int lz = -1; lz <= 16; lz++)
            for (int lx = -1; lx <= 16; lx++) {
                Raw r = raw(world, x0 + lx, z0 + lz);
                raws[(lz + 1) * 18 + lx + 1] = r;
                any |= r.k > 0.0;
            }
        if (!any && tors.isEmpty()) return;
        for (int lz = 0; lz < 16; lz++)
            for (int lx = 0; lx < 16; lx++) {
                int x = x0 + lx, z = z0 + lz;
                int m = (lz + 1) * 18 + lx + 1;
                if (raws[m].k <= 0.0) continue;
                int g = ground.at(x, z);
                if (g == Detail.NONE) continue;
                Column c = world.cachedColumn(x, z);
                double[] p = world.mapPoint(x, z);
                String[] rw = Boulders.rock(world, c, p[0], p[1], false);
                String rock = rw[0], weathered = rw[1];
                int th = 0;
                for (Tor t : tors) th = Math.max(th, t.height(x, z));
                if (th > 0) {
                    for (int y = g + 1; y <= g + th; y++)
                        if (open.at(x, y, z)) out.add(new Placed(x, y, z, torBlock(seed, x, y, z, rock, weathered)));
                    continue;
                }
                Lot lot = lot(raws[m], raws[m + 1], raws[m - 1], raws[m + 18], raws[m - 18]);
                // a snow patch, lying flush in the ground (no step at its edge)
                if (lot.snow) {
                    out.add(new Placed(x, g, z, "minecraft:snow_block"));
                    continue;
                }
                // the rubble underfoot, and the frost-split slabs on it
                if (lot.cover != NONE)
                    out.add(new Placed(x, g, z, lot.cover == GRAVEL ? "minecraft:gravel" : lot.cover == WEATHERED ? weathered : rock));
                for (int y = g + 1; y <= g + lot.frost; y++) {
                    if (!open.at(x, y, z)) break;
                    out.add(new Placed(x, y, z, torBlock(seed, x, y, z, rock, weathered)));
                }
            }
    }
}
