package horizons.ranges.map;

import java.util.ArrayList;
import java.util.List;

/**
 * The shores' detail (port of continents/shores.rs; the coasts pass), built with the rest of the small-scale detail
 * ({@link Detail}):
 *
 * <ul>
 *   <li>palms: on the warm seas' beaches, spaced in groves with gaps between, palm trees of vanilla's jungle log and
 *       leaves: a tall thin trunk curving out over the sand toward the water, and a star of five to seven fronds;
 *   <li>shore ice: in the cold seas, the shallows along the shore iced over a few blocks out, raggedly, and the narrow
 *       inlets frozen across;
 *   <li>rock pools on the rocky shores' platforms, sea rocks (stacks, arches, skerries, icebergs, islets), reef flats
 *       and kelp beds, dune grass, and the clearing of trees off a rocky shelf and of the game's ice spires.
 * </ul>
 */
public final class Shores {
    private Shores() {}

    /** Palms: the cell (blocks) each may stand in, the share of cells with one where the grove noise is full, the grove
     * noise's period (blocks), and the reach of a palm (blocks from its foot) a chunk looks out for. */
    static final int PALM0 = 10;
    static final double PALM1 = 0.8, PALM2 = 70.0;
    static final int PALM3 = 10;
    /** Shore ice: how deep the shallows it covers (blocks of water at most, and the noise's swing), and how far across
     * (blocks) an inlet freezes over. */
    static final float ICE0 = 2.5f, ICE1 = 2.0f;
    static final int ICE2 = 14;

    static final String LOG = "minecraft:jungle_log[axis=y]";
    static final String LEAVES = "minecraft:jungle_leaves[persistent=true]";

    private static final double TAU = 2.0 * Math.PI;

    static double unit(long seed, int x, int z, long salt) {
        return (double) (Ops.mix4(seed ^ 0x9A1BL, x, z, salt) >>> 11) / (double) (1L << 53);
    }

    /** Whether a palm may stand on the column: a warm sea's beach, its own sand, near the water. */
    static boolean palmGround(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        if (c.water > Column.DRY || c.ground < 62.5f || c.ground > 68.0f || c.toSea > 18.0f || Ecology.klass(c) < 3) return false;
        boolean beach = Ecology.surface(world, x, z, c) == Ecology.B.BEACH.ordinal();
        // (none by a stream's water, whose banks it would stand over: the crown's reach clear of it)
        boolean stream = false;
        for (int dz = -5; dz <= 5 && !stream; dz += 2)
            for (int dx = -5; dx <= 5; dx += 2)
                if (world.cachedColumn(x + dx, z + dz).water > Column.DRY) {
                    stream = true;
                    break;
                }
        if (!(beach && !stream)) return false;
        double cover = Surface.landCover(world, x, z);
        return cover == -1.0 || cover == 4.0;
    }

    /** The foot of the palm cell holding x z (where a palm would stand in it, if one does): {x, z}. */
    public static int[] palmFoot(World world, int x, int z) {
        int i = Math.floorDiv(x, PALM0), j = Math.floorDiv(z, PALM0);
        return new int[] {i * PALM0 + (int) (unit(world.seed(), i, j, 1) * PALM0), j * PALM0 + (int) (unit(world.seed(), i, j, 2) * PALM0)};
    }

    /** A palm at the column x z, if one stands there: its blocks, whole (null if none). */
    public static List<Placed> palm(World world, int x, int z) {
        long seed = world.seed();
        int i = Math.floorDiv(x, PALM0), j = Math.floorDiv(z, PALM0);
        // (the cell's own foot: one place in it)
        int fx = i * PALM0 + (int) (unit(seed, i, j, 1) * PALM0);
        int fz = j * PALM0 + (int) (unit(seed, i, j, 2) * PALM0);
        if (fx != x || fz != z) return null;
        // (groves on most warm beaches, gaps between)
        double grove = Ops.smooth(-0.4, 0.05, Ops.fbm(seed ^ 0x9A1CL, x, z, PALM2, 2));
        if (unit(seed, i, j, 3) > PALM1 * grove || !palmGround(world, x, z)) return null;
        Column c = world.cachedColumn(x, z);
        int y0 = (int) Math.ceil(c.ground);
        // a tall thin trunk, 9 to 13
        int h = 9 + (int) (unit(seed, i, j, 10) * 5.0);
        // its lean: out down the beach toward the water (its aspect), stepping over every 2 or 3 blocks (a curve); one
        // in six nearly straight
        double a = (double) c.aspect + (unit(seed, i, j, 12) - 0.5) * 1.2;
        double lean = unit(seed, i, j, 13) < 0.17 ? 1.5 : 2.5 + 2.0 * unit(seed, i, j, 14);
        double ux = RustTrig.cos(a), uz = RustTrig.sin(a);
        List<Placed> v = new ArrayList<>();
        int px = 0, pz = 0;
        int tx = x, ty = y0, tz = z;
        for (int k = 0; k < h; k++) {
            double f = Math.pow((double) k / (double) (h - 1), 1.6);
            int ox = (int) Ops.round(lean * f * ux), oz = (int) Ops.round(lean * f * uz);
            // (where it steps over, a log at the step too, so the trunk stays joined face to face)
            if (ox != px || oz != pz) {
                v.add(new Placed(x + px, y0 + k, z + pz, LOG));
                if (ox != px && oz != pz) v.add(new Placed(x + ox, y0 + k, z + pz, LOG));
            }
            tx = x + ox;
            ty = y0 + k;
            tz = z + oz;
            v.add(new Placed(tx, ty, tz, LOG));
            px = ox;
            pz = oz;
        }
        // the crown: a leaf capping the trunk and five to seven long fronds out from it, star-like and open
        v.add(new Placed(tx, ty + 1, tz, LEAVES));
        int n = 5 + (int) (unit(seed, i, j, 15) * 3.0);
        double a0 = TAU * unit(seed, i, j, 16);
        int len = 4 + (unit(seed, i, j, 11) < 0.35 && h >= 11 ? 1 : 0);
        int[] used = new int[n];
        int nUsed = 0;
        for (int k = 0; k < n; k++) {
            double ang = a0 + TAU * (double) k / (double) n + (unit(seed, i, j, 30 + k) - 0.5) * 0.4;
            int dx = (int) Ops.round(RustTrig.cos(ang)), dz = (int) Ops.round(RustTrig.sin(ang));
            int code = (dx + 1) * 3 + (dz + 1);
            boolean seen = false;
            for (int u = 0; u < nUsed; u++) seen |= used[u] == code;
            if ((dx == 0 && dz == 0) || seen) continue;
            used[nUsed++] = code;
            // (a diagonal frond a block shorter: its steps are longer)
            int l = dx != 0 && dz != 0 ? len - 1 : len;
            for (int s = 1; s <= l; s++) {
                int y = ty + 1 - Math.max(s - 2, 0);
                v.add(new Placed(tx + dx * s, y, tz + dz * s, LEAVES));
                if (s == l) v.add(new Placed(tx + dx * s, y - 1, tz + dz * s, LEAVES));
            }
        }
        return v;
    }

    /** Whether a sea column is iced over at its top: a frozen sea's shallows along the shore, raggedly, or an inlet
     * narrow enough to freeze across. */
    static boolean iced(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        if (c.ground >= 62.0f || c.water > Column.DRY || c.toSea > 0.0f || Ecology.klass(c) > 0) return false;
        float n = (float) Ops.fbm(world.seed() ^ 0x1CE5L, x, z, 16.0, 2);
        if (62.0f - c.ground <= ICE0 + ICE1 * n) return true;
        // an inlet: land within ICE2 on two opposite sides
        return land(world, x, z, 1, 0) && land(world, x, z, -1, 0) || land(world, x, z, 0, 1) && land(world, x, z, 0, -1)
                || land(world, x, z, 1, 1) && land(world, x, z, -1, -1) || land(world, x, z, 1, -1) && land(world, x, z, -1, 1);
    }

    private static boolean land(World world, int x, int z, int dx, int dz) {
        for (int k = 1; k <= ICE2 / 2; k++) if (world.cachedColumn(x + 2 * k * dx, z + 2 * k * dz).ground >= 62.0f) return true;
        return false;
    }

    /** Rock pools: the cell (blocks) each may lie in, the share of cells with one where the shore suits, and the most a
     * pool reaches from its middle (blocks), its rim a block further. */
    public static final int POOL0 = 6;
    public static final double POOL1 = 0.9, POOL2 = 3.2;

    /** Whether a column is a rocky shore's platform by the water. */
    static boolean platform(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        if (c.water > Column.DRY || !(c.ground >= 62.0f && c.ground < 65.5f) || c.isle || c.toSea > 14.0f || Ecology.arid(c)) return false;
        double code = Surface.landCover(world, x, z);
        boolean stony = Ecology.surface(world, x, z, c) == Ecology.B.STONY_SHORE.ordinal();
        boolean rocky = code == 7.0 || code == Surface.COBBLESTONE || code == Surface.MOSSY_COBBLESTONE || (stony && code == 3.0);
        return rocky && Surface.slope(world, x, z) < 0.6 && Surface.seaWithin(world, x, z, 10) && !Surface.seaWithin(world, x, z, 2);
    }

    /** A rock pool (Rust's tuple): its middle, its water's level (y), semi-axes, turn and depth. */
    public record Pool(int x, int z, int level, double a, double b, double turn, int deep) {}

    /** The rock pool in pool cell i j, if one is there (else null). */
    public static Pool poolAt(World world, int i, int j) {
        long seed = world.seed();
        int cx = i * POOL0 + (int) (unit(seed, i, j, 300) * POOL0);
        int cz = j * POOL0 + (int) (unit(seed, i, j, 301) * POOL0);
        // (in clusters along the rocky shores: where a 60-block noise isn't low)
        double cluster = Ops.fbm(seed ^ 0x9A1DL, cx, cz, 60.0, 2);
        if (unit(seed, i, j, 302) > POOL1 * Ops.smooth(-0.6, -0.2, cluster) || !platform(world, cx, cz)) return null;
        int level = Math.clamp((int) Math.floor(world.cachedColumn(cx, cz).ground), 62, 64);
        double a = 1.0 + 2.2 * unit(seed, i, j, 303), b = 1.0 + 2.2 * unit(seed, i, j, 304);
        return new Pool(cx, cz, level, a, b, Math.PI * unit(seed, i, j, 305), unit(seed, i, j, 306) < 0.5 ? 2 : 1);
    }

    /** The top solid block of a column near y (NONE: the sea's water over it). */
    private static int top(Detail.Block block, int x, int z, int y) {
        for (int t = y + 4; t >= y - 5; t--) {
            int b = block.at(x, t, z);
            if (b == 2) return t;
            if (b == 1) return Detail.NONE;
        }
        return y - 6;
    }

    private static final String[] POOL_CORAL = {
        "minecraft:brain_coral_fan[waterlogged=true]", "minecraft:tube_coral_fan[waterlogged=true]", "minecraft:horn_coral[waterlogged=true]",
    };

    /** The rock pools in the chunk at x0 z0: hollows in a rocky shore's platform, water over gravel or sand, growth in
     * them, a rim of rock about each. Each chunk builds its own columns of a pool, from the map. */
    private static void rockPools(World world, int x0, int z0, Detail.Block block, List<Placed> out) {
        long seed = world.seed();
        int reach = (int) Math.ceil(POOL2) + 2;
        for (int j = Math.floorDiv(z0 - reach, POOL0); j <= Math.floorDiv(z0 + 15 + reach, POOL0); j++)
            for (int i = Math.floorDiv(x0 - reach, POOL0); i <= Math.floorDiv(x0 + 15 + reach, POOL0); i++) {
                Pool p = poolAt(world, i, j);
                if (p == null) continue;
                int cx = p.x, cz = p.z, level = p.level, deep = p.deep;
                if (cx + reach < x0 || cx - reach > x0 + 15 || cz + reach < z0 || cz - reach > z0 + 15) continue;
                double ca = RustTrig.cos(p.turn), sa = RustTrig.sin(p.turn);
                int cls = Ecology.klass(world.cachedColumn(cx, cz));
                for (int z = Math.max(cz - reach, z0); z <= Math.min(cz + reach, z0 + 15); z++)
                    for (int x = Math.max(cx - reach, x0); x <= Math.min(cx + reach, x0 + 15); x++) {
                        double e = ellipse(x - cx, z - cz, ca, sa, p.a, p.b, 0.0);
                        if (e <= 1.0) {
                            // the pool: cut down to its level (or filled up to its floor), water, its floor and growth
                            int t = top(block, x, z, level);
                            int d = e < 0.45 ? deep : 1;
                            int floor = level - d;
                            if (t != Detail.NONE) {
                                for (int y = level + 1; y <= t; y++) out.add(new Placed(x, y, z, "minecraft:air"));
                                for (int y = t + 1; y < floor; y++) out.add(new Placed(x, y, z, "minecraft:stone"));
                            } else {
                                for (int y = level - 6; y < floor; y++)
                                    if (block.at(x, y, z) != 2) out.add(new Placed(x, y, z, "minecraft:stone"));
                            }
                            for (int k = 0; k < d; k++) out.add(new Placed(x, level - k, z, "minecraft:water"));
                            double v = unit(seed, x, z, 320);
                            out.add(new Placed(x, floor, z, cls <= 1 || v < 0.3 ? "minecraft:gravel" : "minecraft:sand"));
                            double w = unit(seed, x, z, 321);
                            String grow;
                            if (cls >= 3 && w < 0.12) grow = "minecraft:sea_pickle[pickles=2,waterlogged=true]";
                            else if (cls >= 3 && w < 0.2) grow = POOL_CORAL[(int) (w * 100.0) % 3];
                            // (kelp a block tall, its top under the water's surface)
                            else if (d == 2 && w < 0.32) grow = "minecraft:kelp[age=25]";
                            else if (w < 0.45) grow = "minecraft:seagrass";
                            else grow = null;
                            if (grow != null) out.add(new Placed(x, floor + 1, z, grow));
                        } else if (ellipse(x - cx, z - cz, ca, sa, p.a, p.b, 1.3) <= 1.0) {
                            // its rim: rock up to the pool's level where the ground lies lower or the sea is in
                            int t = top(block, x, z, level);
                            int from = t == Detail.NONE ? level - 6 : t + 1;
                            for (int y = from; y <= level; y++)
                                if (block.at(x, y, z) != 2)
                                    out.add(new Placed(x, y, z, unit(seed, x, z, 322) < 0.3 ? "minecraft:cobblestone" : "minecraft:stone"));
                        }
                    }
            }
    }

    private static double ellipse(int ix, int iz, double ca, double sa, double a, double b, double grow) {
        double dx = ix, dz = iz;
        double p = (dx * ca + dz * sa) / (a + grow), q = (dz * ca - dx * sa) / (b + grow);
        return p * p + q * q;
    }

    /** Sea rocks: the cell (blocks) each may lie in, the share of cells with one where the coast suits, how far off the
     * land (blocks) one may stand, and the most it reaches from its middle (blocks). */
    public static final int ROCKS0 = 36;
    public static final double ROCKS1 = 0.55;
    public static final int ROCKS2 = 30;
    public static final double ROCKS3 = 9.0;

    /** A sea rock's kind: a stack (temperate, now and then an arch through it), a skerry (cold), an iceberg (frozen) or
     * a rocky islet (warm). */
    public enum Rock {
        STACK, ARCH, SKERRY, ICEBERG, ISLET
    }

    /** A sea rock (Rust's tuple): its middle, kind, radii, turn and height over the water. */
    public record SeaRock(int x, int z, Rock kind, double a, double b, double turn, int high) {}

    /** The sea rock in rock cell i j, if one is there (else null). */
    public static SeaRock rockAt(World world, int i, int j) {
        long seed = world.seed();
        int cx = i * ROCKS0 + (int) (unit(seed, i, j, 400) * ROCKS0);
        int cz = j * ROCKS0 + (int) (unit(seed, i, j, 401) * ROCKS0);
        double cluster = Ops.fbm(seed ^ 0x9A1EL, cx, cz, 220.0, 2);
        // (the cold seas' skerries the commonest; the frozen seas' icebergs fewer, larger)
        Column c0 = world.cachedColumn(cx, cz);
        double share = Ecology.klass(c0) == 0 ? 0.6 : c0.temperature < -0.1f ? 0.85 : ROCKS1;
        if (unit(seed, i, j, 402) > share * Ops.smooth(-0.35, 0.1, cluster)) return null;
        Column c = world.cachedColumn(cx, cz);
        float depth = 62.0f - c.ground;
        int cls = Ecology.klass(c);
        // (an iceberg drifts: anywhere on a frozen sea up to 30 deep; the rest stand in the shallows)
        if (c.water > Column.DRY || c.toSea > 0.0f || c.isle || !(depth >= 1.5f && depth < (cls == 0 ? 30.0f : 12.0f))) return null;
        // the land near: within ROCKS2 blocks on some ray, the mainland's (not an island's); and how high it stands
        boolean found = false;
        float near = 0.0f;
        for (int k = 0; k < 8; k++) {
            double a = TAU * (double) k / 8.0;
            for (int d = 4; d <= ROCKS2; d += 4) {
                Column q = world.cachedColumn(cx + (int) ((double) d * RustTrig.cos(a)), cz + (int) ((double) d * RustTrig.sin(a)));
                if (q.ground >= 62.0f && !q.isle) {
                    Column back = world.cachedColumn(cx + (int) ((double) (d + 12) * RustTrig.cos(a)), cz + (int) ((double) (d + 12) * RustTrig.sin(a)));
                    near = Math.max(found ? near : 0.0f, Math.max(back.ground, q.ground));
                    found = true;
                    break;
                }
            }
        }
        if (cls != 0 && !found) return null;
        float land = found ? near : 0.0f;
        double turn = Math.PI * unit(seed, i, j, 403);
        double u4 = unit(seed, i, j, 404), u5 = unit(seed, i, j, 405), u6 = unit(seed, i, j, 406);
        switch (cls) {
            // (5 to 12 by 4 to 9 from its middle at the water, 6 to 18 high)
            case 0: return new SeaRock(cx, cz, Rock.ICEBERG, 5.0 + 7.0 * u4, 4.0 + 5.0 * u5, turn, 6 + (int) (u6 * 12.0));
            // (4 to 15 across, 1 to 4 over the water)
            case 1: return new SeaRock(cx, cz, Rock.SKERRY, 2.5 + 5.0 * u4, 2.0 + 4.0 * u5, turn, 1 + (int) (u6 * 4.0));
            case 2: {
                // (off a headland or a rocky shore: high ground behind, or the rocky kinds of shore)
                double[] p = world.mapPoint(cx, cz);
                int kind = World.shoreKind(seed, p[0], p[1], c.temperature);
                boolean rocky = kind == World.SHORE_ROCKY || kind == World.SHORE_BOULDERS;
                if (land < 70.0f && !rocky) {
                    // (off a low temperate coast: a low rocky islet, a skerry, now and then)
                    return unit(seed, i, j, 408) < 0.5
                            ? new SeaRock(cx, cz, Rock.SKERRY, 2.5 + 4.0 * u4, 2.0 + 3.0 * u5, turn, 1 + (int) (u6 * 3.0)) : null;
                }
                double a = 2.0 + 2.8 * u4, b = 2.0 + 2.0 * u5;
                boolean arch = Math.max(a, b) > 3.6 && unit(seed, i, j, 407) < 0.45 && u6 > 0.2;
                return new SeaRock(cx, cz, arch ? Rock.ARCH : Rock.STACK, a, b, turn, 7 + (int) (u6 * 15.0));
            }
            default:
                return unit(seed, i, j, 407) < 0.5
                        ? new SeaRock(cx, cz, Rock.ISLET, 3.0 + 4.0 * u4, 2.5 + 3.0 * u5, turn, 2 + (int) (u6 * 4.0)) : null;
        }
    }

    /** The sea rocks' blocks in the chunk at x0 z0 (whole rocks across chunks: each chunk builds its own columns). */
    private static void seaRocks(World world, int x0, int z0, Detail.Block block, List<Placed> out) {
        long seed = world.seed();
        // (an iceberg's skirt under the water reaches 1.35 of its size: 12 * 1.35)
        int reach = 17;
        for (int j = Math.floorDiv(z0 - reach, ROCKS0); j <= Math.floorDiv(z0 + 15 + reach, ROCKS0); j++)
            for (int i = Math.floorDiv(x0 - reach, ROCKS0); i <= Math.floorDiv(x0 + 15 + reach, ROCKS0); i++) {
                SeaRock r = rockAt(world, i, j);
                if (r == null) continue;
                int cx = r.x, cz = r.z;
                Rock kind = r.kind;
                double a = r.a, b = r.b;
                if (cx + reach < x0 || cx - reach > x0 + 15 || cz + reach < z0 || cz - reach > z0 + 15) continue;
                double ca = RustTrig.cos(r.turn), sa = RustTrig.sin(r.turn);
                for (int z = Math.max(cz - reach, z0); z <= Math.min(cz + reach, z0 + 15); z++)
                    for (int x = Math.max(cx - reach, x0); x <= Math.min(cx + reach, x0 + 15); x++) {
                        double dx = x - cx, dz = z - cz;
                        double p = (dx * ca + dz * sa) / a, q = (dz * ca - dx * sa) / b;
                        // (ragged: its outline wobbles a block or so)
                        double wob = 0.18 * Ops.fbm(seed ^ 0x57ACL, x, z, 5.0, 2);
                        double e = Math.sqrt(p * p + q * q) + wob;
                        if (kind == Rock.ICEBERG) {
                            // one solid mass from the sea's floor, a skirt under the water about it
                            Column col = world.cachedColumn(x, z);
                            int at = block.at(x, 62, z);
                            if (e > 1.35 || col.ground >= 62.0f || col.toSea > 0.0f || !(at == 1 || at == 2)) continue;
                        } else if (e > 1.0 || block.at(x, 62, z) != 1) continue;
                        double h = r.high;
                        int top;
                        switch (kind) {
                            // (sheer sides, a ragged top)
                            case STACK, ARCH -> {
                                double t = Ops.clamp((e - 0.6) / 0.4, 0.0, 1.0);
                                top = 62 + (int) Ops.round(h * (1.0 - 0.5 * (t * t)) - 1.5 * unit(seed, x, z, 401));
                            }
                            // (a broad base tapering to two or three peaks; under the water past its edge)
                            case ICEBERG -> {
                                if (e > 1.0) top = 62 + (-2 - (int) (4.0 * (e - 1.0) / 0.35));
                                else {
                                    double peaks = 0.7 + 0.6 * Ops.clamp(0.5 + Ops.fbm(seed ^ 0x1CEBL, x, z, Math.max(a, b) * 0.7, 2), 0.0, 1.0);
                                    top = 62 + (int) Ops.round(h * Math.pow(1.0 - e, 1.4) * peaks + 1.0);
                                }
                            }
                            default -> top = 62 + (int) Ops.max(Ops.round(h * (1.0 - e * e) + 0.6 * unit(seed, x, z, 401)), 1.0);
                        }
                        // its foot: the sea's floor under the column
                        int floor = 61;
                        while (floor > 30 && block.at(x, floor, z) != 2) floor--;
                        for (int y = floor + 1; y <= top; y++) {
                            // an arch: a tunnel through its middle along the short way, a few blocks over the water
                            if (kind == Rock.ARCH && top >= 70 && Math.abs(p) < 0.42 && y >= 62 && y <= 66) {
                                if (y > 62) out.add(new Placed(x, y, z, "minecraft:air"));
                                continue;
                            }
                            double v = unit(seed, x, Math.floorDiv(y, 2) + 7 * z, 402);
                            String name;
                            switch (kind) {
                                case ICEBERG -> name = e < 0.45 && y < top - 1 ? "minecraft:blue_ice" : "minecraft:packed_ice";
                                case SKERRY -> name = y == top && v < 0.3 ? "minecraft:cobblestone" : v < 0.15 ? "minecraft:andesite" : "minecraft:stone";
                                case ISLET -> name = y == top && v < 0.4 ? "minecraft:gravel" : "minecraft:stone";
                                default -> {
                                    // beds across it (the coast's own), a tuft of grass on a broad stack's top
                                    if (y == top && e < 0.5 && Math.min(a, b) > 2.6 && top >= 72) name = "minecraft:grass_block";
                                    else if (Math.floorMod(y + (int) (2.0 * wob), 5) == 0) name = "minecraft:andesite";
                                    else if (v < 0.12) name = "minecraft:tuff";
                                    else name = "minecraft:stone";
                                }
                            }
                            out.add(new Placed(x, y, z, name));
                        }
                    }
            }
    }

    private static final String[] CORAL = {"tube", "brain", "bubble", "fire", "horn"};
    private static final String[] CORAL_BLOCK = {
        "minecraft:tube_coral_block", "minecraft:brain_coral_block", "minecraft:bubble_coral_block", "minecraft:fire_coral_block",
        "minecraft:horn_coral_block",
    };
    private static final String[] CORAL_GROWTH = {
        "minecraft:tube_coral[waterlogged=true]", "minecraft:brain_coral_fan[waterlogged=true]", "minecraft:bubble_coral[waterlogged=true]",
        "minecraft:fire_coral_fan[waterlogged=true]", "minecraft:horn_coral[waterlogged=true]",
    };

    /** The warm seas' reef flats and the cooler seas' kelp. */
    private static void reefs(World world, int x0, int z0, Detail.Block block, List<Placed> out) {
        long seed = world.seed();
        for (int z = z0; z < z0 + 16; z++)
            for (int x = x0; x < x0 + 16; x++) {
                Column c = world.cachedColumn(x, z);
                float depth = 62.0f - c.ground;
                if (c.water > Column.DRY || c.toSea > 0.0f || !(depth >= 1.0f && depth < 16.0f) || block.at(x, 62, z) != 1) continue;
                int cls = Ecology.klass(c);
                double fx = x, fz = z;
                int floor = 61;
                while (floor > 44 && block.at(x, floor, z) != 2) floor--;
                if (block.at(x, floor, z) != 2 || floor > 60) continue;
                double v = unit(seed, x, z, 500);
                if (cls >= 3 && depth <= 6.0f) {
                    // (about the islands and atolls broadly; along the mainland's warm coasts in fewer patches)
                    double patch = Ops.fbm(seed ^ 0x2EEFL, fx, fz, 18.0, 2);
                    if (patch < (c.isle ? -0.1 : 0.3)) continue;
                    int kind = (int) Ops.clamp((Ops.fbm(seed ^ 0x2EF0L, fx, fz, 9.0, 1) + 1.0) * 2.5, 0.0, 4.99);
                    out.add(new Placed(x, floor, z, CORAL_BLOCK[kind]));
                    // (a coral block a block higher now and then: the reef's knobs)
                    int top = floor;
                    if (v < 0.18 && floor + 1 < 61) {
                        top++;
                        out.add(new Placed(x, top, z, "minecraft:brain_coral_block"));
                    }
                    if (top + 1 < 62) {
                        double w = unit(seed, x, z, 501);
                        String grow = w < 0.12 ? "minecraft:sea_pickle[pickles=3,waterlogged=true]" : w < 0.4 ? CORAL_GROWTH[kind] : null;
                        if (grow != null) out.add(new Placed(x, top + 1, z, grow));
                    }
                } else if (cls >= 1 && cls <= 2 && depth >= 2.5f) {
                    // kelp: beds over tens of blocks in the shallows and out
                    if (Ops.fbm(seed ^ 0x2EF1L, fx, fz, 26.0, 2) < -0.1 || v > 0.6) continue;
                    int top = Math.min(60 - (int) (unit(seed, x, z, 502) * 4.0), 60);
                    if (top <= floor + 1) continue;
                    for (int y = floor + 1; y < top; y++) out.add(new Placed(x, y, z, "minecraft:kelp_plant"));
                    out.add(new Placed(x, top, z, "minecraft:kelp[age=25]"));
                }
            }
    }

    /** Tufts of dry grass on the dunes behind a sand beach (cold to warm), in patches. */
    private static void duneGrass(World world, int x0, int z0, Detail.Ground ground, Detail.Block block, List<Placed> out) {
        long seed = world.seed();
        for (int z = z0; z < z0 + 16; z++)
            for (int x = x0; x < x0 + 16; x++) {
                Column c = world.cachedColumn(x, z);
                if (c.water > Column.DRY || c.isle || c.toSea > 40.0f || !(c.ground >= 63.0f && c.ground < 76.0f)) continue;
                int cls = Ecology.klass(c);
                if (!(cls >= 1 && cls <= 3) || Ecology.arid(c)) continue;
                double patch = Ops.fbm(seed ^ 0xD0E5L, x, z, 12.0, 2);
                double v = unit(seed, x, z, 600);
                if (patch < -0.05 || v > 0.4) continue;
                if (Surface.landCover(world, x, z) != 4.0 || Surface.touchesSea(world, x, z)) continue;
                int t = ground.at(x, z);
                if (t == Detail.NONE) continue;
                if (block.at(x, t + 1, z) != 0 || block.at(x, t + 2, z) != 0) continue;
                out.add(new Placed(x, t + 1, z, v < 0.12 ? "minecraft:tall_dry_grass" : "minecraft:short_dry_grass"));
            }
    }

    /** Clears the trees off a rocky shore's low ground (a shelf's rock, shingle or cobbles, or a stony shore's, under
     * y 66). A block is `3` here for wood. */
    private static void clearShelfWood(World world, int x0, int z0, Detail.Block block, List<Placed> out) {
        for (int z = z0; z < z0 + 16; z++)
            for (int x = x0; x < x0 + 16; x++) {
                Column c = world.cachedColumn(x, z);
                if (c.ground >= 66.0f || c.ground < 61.0f || c.water > Column.DRY || c.toSea > 40.0f) continue;
                double cover = Surface.landCover(world, x, z);
                boolean shelf = cover == 3.0 || cover == 7.0 || cover == Surface.COBBLESTONE || cover == Surface.MOSSY_COBBLESTONE
                        || (cover != 4.0 && cover != 15.0 && Ecology.surface(world, x, z, c) == Ecology.B.STONY_SHORE.ordinal());
                if (!shelf) continue;
                int g = (int) Ops.round(c.ground);
                for (int y = g - 1; y <= g + 16; y++) if (block.at(x, y, z) == 3) out.add(new Placed(x, y, z, "minecraft:air"));
            }
    }

    /** Clears the frozen seas of the game's own ice spires: every block over the water in a frozen sea's column goes. */
    private static void clearSpires(World world, int x0, int z0, Detail.Block block, List<Placed> out) {
        for (int z = z0; z < z0 + 16; z++)
            for (int x = x0; x < x0 + 16; x++) {
                Column c = world.cachedColumn(x, z);
                if (c.ground >= 62.0f || c.toSea > 0.0f || c.isle || c.water > Column.DRY || Ecology.klass(c) > 0) continue;
                for (int y = 63; y <= 130; y++) if (block.at(x, y, z) != 0) out.add(new Placed(x, y, z, "minecraft:air"));
            }
    }

    /** The shores' blocks in the chunk at x0 z0. `ground`: a column's top solid block; `block`: 0 air, 1 water, 2
     * anything else (3 wood). */
    public static void build(World world, int x0, int z0, Detail.Ground ground, Detail.Block block, List<Placed> out) {
        Column mid = world.cachedColumn(x0 + 8, z0 + 8);
        // (nothing far from the sea: a chunk's columns all lie within 12 of its middle's distance)
        if (mid.toSea > 40.0f) return;
        clearShelfWood(world, x0, z0, block, out);
        rockPools(world, x0, z0, block, out);
        duneGrass(world, x0, z0, ground, block, out);
        clearSpires(world, x0, z0, block, out);
        seaRocks(world, x0, z0, block, out);
        reefs(world, x0, z0, block, out);
        int cls = Ecology.klass(mid);
        long seed = world.seed();
        if (cls >= 2) {
            int pad = PALM3;
            for (int j = Math.floorDiv(z0 - pad, PALM0); j <= Math.floorDiv(z0 + 15 + pad, PALM0); j++)
                for (int i = Math.floorDiv(x0 - pad, PALM0); i <= Math.floorDiv(x0 + 15 + pad, PALM0); i++) {
                    int fx = i * PALM0 + (int) (unit(seed, i, j, 1) * PALM0);
                    int fz = j * PALM0 + (int) (unit(seed, i, j, 2) * PALM0);
                    if (fx < x0 - pad || fx > x0 + 15 + pad || fz < z0 - pad || fz > z0 + 15 + pad) continue;
                    List<Placed> v = palm(world, fx, fz);
                    if (v == null) continue;
                    for (Placed p : v)
                        if (p.x() >= x0 && p.x() < x0 + 16 && p.z() >= z0 && p.z() < z0 + 16 && block.at(p.x(), p.y(), p.z()) == 0) out.add(p);
                }
        }
        if (cls <= 1)
            for (int z = z0; z < z0 + 16; z++)
                for (int x = x0; x < x0 + 16; x++)
                    if (iced(world, x, z) && block.at(x, 62, z) == 1) out.add(new Placed(x, 62, z, "minecraft:ice"));
    }
}
