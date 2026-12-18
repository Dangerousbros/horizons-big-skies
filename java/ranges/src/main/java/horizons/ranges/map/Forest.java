package horizons.ranges.map;

import java.util.List;

/**
 * The forest floor (port of continents/forest.rs; docs/small-scale.md item 5), built at decoration ({@link Detail})
 * before the trees: what lies under a wood's trees. The logs and stumps here are of the wood's own species.
 *
 * <ul>
 *   <li>Fallen logs: in a LOG_CELL cell in a grove (more in old growth), a log LOG0 to LOG1 long lying along x or z
 *       on near-level ground, moss carpet on it where it is wet or old, its root end a torn-up root plate of rooted
 *       dirt, a few mushrooms by it in the shade.
 *   <li>Stumps: a log a block or two high, here and there in the groves.
 *   <li>The ground: patches of podzol, coarse dirt and moss on the grass.
 *   <li>Mushroom clusters in the dark woods, and fewer in the conifers.
 *   <li>Glades: flowers of the wood's kind on their grass.
 * </ul>
 */
public final class Forest {
    private Forest() {}

    static final int LOG_CELL = 12;
    static final int LOG0 = 4, LOG1 = 7;
    static final int MUSHROOM_CELL = 12;
    /** The stand is sampled every STAND blocks (its fields are smooth): a chunk and 8 blocks about it. */
    static final int STAND = 4;

    private static final double TAU = 2.0 * Math.PI;

    static double unit(long seed, int x, int z, long salt) {
        return (double) (Ops.mix4(seed ^ 0xF04E57L, x, z, salt) >>> 11) / (double) (1L << 53);
    }

    enum Kind {
        BROAD, CONIFER, DARK
    }

    /** A wood's log and kind (Rust's {@code (&'static str, Kind)}). */
    record Wood(String log, Kind kind) {}

    private static final Wood DARK_OAK = new Wood("minecraft:dark_oak_log", Kind.DARK),
            PALE_OAK = new Wood("minecraft:pale_oak_log", Kind.DARK), BIRCH = new Wood("minecraft:birch_log", Kind.BROAD),
            SPRUCE = new Wood("minecraft:spruce_log", Kind.CONIFER), JUNGLE = new Wood("minecraft:jungle_log", Kind.BROAD),
            CHERRY = new Wood("minecraft:cherry_log", Kind.BROAD), OAK = new Wood("minecraft:oak_log", Kind.BROAD);

    /** The wood's kind from its biome's name: its log, and whether it is a wood at all (null: none). */
    static Wood wood(String n) {
        if (n.contains("mangrove") || n.contains("swamp") || n.contains("mushroom")) return null;
        if (n.contains("dark_forest")) return DARK_OAK;
        if (n.contains("pale_garden")) return PALE_OAK;
        if (n.contains("birch")) return BIRCH;
        if (n.contains("taiga") || n.contains("grove") || n.contains("snowy")) return SPRUCE;
        if (n.contains("jungle")) return JUNGLE;
        if (n.contains("cherry")) return CHERRY;
        if (n.contains("forest") || n.contains("windswept")) return OAK;
        return null;
    }

    /** What the floor knows of a stand. */
    private record S(float grove, float old, float wet, Wood wood) {
        static final S NONE = new S(0f, 0f, 0f, null);
    }

    private static S stand(World world, int x, int z) {
        // (no wood on a volcano's cone, peaks.rs)
        if (world.cachedColumn(x, z).peak == 2) return S.NONE;
        Ecology.Stand st = Ecology.stand(world, x, z);
        if (st.biome < 0) return S.NONE;
        return new S(st.grove, st.old, st.wet, wood(Ecology.NAMES[st.biome]));
    }

    private static final String[] LOGS = {
        "minecraft:oak_log", "minecraft:spruce_log", "minecraft:birch_log", "minecraft:dark_oak_log", "minecraft:jungle_log",
        "minecraft:cherry_log", "minecraft:pale_oak_log",
    };
    private static final String[] X = {
        "minecraft:oak_log[axis=x]", "minecraft:spruce_log[axis=x]", "minecraft:birch_log[axis=x]",
        "minecraft:dark_oak_log[axis=x]", "minecraft:jungle_log[axis=x]", "minecraft:cherry_log[axis=x]",
        "minecraft:pale_oak_log[axis=x]",
    };
    private static final String[] Z = {
        "minecraft:oak_log[axis=z]", "minecraft:spruce_log[axis=z]", "minecraft:birch_log[axis=z]",
        "minecraft:dark_oak_log[axis=z]", "minecraft:jungle_log[axis=z]", "minecraft:cherry_log[axis=z]",
        "minecraft:pale_oak_log[axis=z]",
    };

    static String axis(String log, char a) {
        int i = 0;
        for (int k = 0; k < LOGS.length; k++)
            if (LOGS[k].equals(log)) {
                i = k;
                break;
            }
        return a == 'x' ? X[i] : a == 'z' ? Z[i] : LOGS[i];
    }

    private static final int W = (16 + 16) / STAND + 1;
    private static final int[][] RING = {{10, 0}, {-10, 0}, {0, 10}, {0, -10}};
    private static final String[] BROAD = {
        "minecraft:poppy", "minecraft:dandelion", "minecraft:oxeye_daisy", "minecraft:cornflower",
        "minecraft:lily_of_the_valley", "minecraft:azure_bluet",
    };
    private static final String[] CONIFER = {"minecraft:fern", "minecraft:poppy", "minecraft:lily_of_the_valley"};

    private static S at(S[] grid, int x0, int z0, int x, int z) {
        int i = Math.clamp((x - x0 + 8 + STAND / 2) / STAND, 0, W - 1), j = Math.clamp((z - z0 + 8 + STAND / 2) / STAND, 0, W - 1);
        return grid[j * W + i];
    }

    private static boolean inside(int x0, int z0, int x, int z) {
        return x >= x0 && x < x0 + 16 && z >= z0 && z < z0 + 16;
    }

    /** The forest floor's blocks in the chunk at x0 z0: `ground` (a column's ground's top block), `soil` (whether a
     * block is soil), `open` (air or a plant). */
    public static void build(World world, int x0, int z0, Detail.Ground ground, Detail.Test soil, Detail.Test open, List<Placed> out) {
        long seed = world.seed();
        // the stand on a grid over the chunk and 8 blocks about it
        S[] grid = new S[W * W];
        boolean any = false;
        for (int k = 0; k < W * W; k++) {
            grid[k] = stand(world, x0 - 8 + (k % W) * STAND, z0 - 8 + (k / W) * STAND);
            any |= grid[k].wood != null && grid[k].grove > 0.3f;
        }
        if (!any) return;
        // the ground: podzol, coarse dirt and moss patches; glade flowers; stumps
        for (int lz = 0; lz < 16; lz++)
            for (int lx = 0; lx < 16; lx++) {
                int x = x0 + lx, z = z0 + lz;
                S s = at(grid, x0, z0, x, z);
                if (s.wood == null) continue;
                String log = s.wood.log;
                Kind kind = s.wood.kind;
                Column c = world.cachedColumn(x, z);
                if (c.water > Column.DRY || c.toWater < 1.5f || c.peak == 2) continue;
                int g = ground.at(x, z);
                if (g == Detail.NONE) continue;
                if (!soil.at(x, g, z)) continue;
                double fx = x, fz = z;
                if (s.grove > 0.5f) {
                    double a = Ops.fbm(seed ^ 0xF0D1L, fx, fz, 16.0, 2);
                    double b = Ops.fbm(seed ^ 0xF0D2L, fx, fz, 11.0, 2);
                    double podzol = kind == Kind.CONIFER ? 0.1 : 0.35 - 0.3 * s.old;
                    if (a > podzol) out.add(new Placed(x, g, z, "minecraft:podzol"));
                    else if (s.wet > 0.3 && b > 0.3) out.add(new Placed(x, g, z, "minecraft:moss_block"));
                    else if (b < -0.45) out.add(new Placed(x, g, z, "minecraft:coarse_dirt"));
                    // a stump
                    if (unit(seed, x, z, 1) < 0.015 * s.grove && open.at(x, g + 1, z)) {
                        out.add(new Placed(x, g + 1, z, axis(log, 'y')));
                        if (unit(seed, x, z, 2) < 0.35 && open.at(x, g + 2, z)) out.add(new Placed(x, g + 2, z, axis(log, 'y')));
                        else if (Math.max(s.wet, s.old) > 0.3 && open.at(x, g + 2, z))
                            out.add(new Placed(x, g + 2, z, "minecraft:moss_carpet"));
                    }
                    continue;
                }
                // a glade in the wood: flowers on its grass
                if (s.grove < 0.35f) {
                    int ring = 0;
                    for (int[] d : RING) if (at(grid, x0, z0, x + d[0], z + d[1]).grove > 0.5f) ring++;
                    if (ring >= 3 && unit(seed, x, z, 3) < 0.14 && open.at(x, g + 1, z)) {
                        double pick = unit(seed, x, z, 4);
                        String f = kind == Kind.CONIFER ? CONIFER[(int) (pick * 3.0) % 3] : BROAD[(int) (pick * 6.0) % 6];
                        out.add(new Placed(x, g + 1, z, f));
                    }
                }
            }
        // fallen logs (and their root mounds), from the cells about the chunk
        for (int j = Math.floorDiv(z0 - LOG1 - 2, LOG_CELL); j <= Math.floorDiv(z0 + 15 + LOG1 + 2, LOG_CELL); j++)
            for (int i = Math.floorDiv(x0 - LOG1 - 2, LOG_CELL); i <= Math.floorDiv(x0 + 15 + LOG1 + 2, LOG_CELL); i++) {
                int x = i * LOG_CELL + (int) (LOG_CELL * unit(seed, i, j, 10));
                int z = j * LOG_CELL + (int) (LOG_CELL * unit(seed, i, j, 11));
                S s = stand(world, x, z);
                if (s.wood == null) continue;
                String log = s.wood.log;
                Kind kind = s.wood.kind;
                if (s.grove < 0.45f || unit(seed, i, j, 12) > 0.5 + 0.4 * s.old) continue;
                int len = LOG0 + (int) ((double) (LOG1 - LOG0 + 1) * unit(seed, i, j, 13));
                int dx, dz;
                char a;
                if (unit(seed, i, j, 14) < 0.5) {
                    dx = 1;
                    dz = 0;
                    a = 'x';
                } else {
                    dx = 0;
                    dz = 1;
                    a = 'z';
                }
                // level ground along it, dry, out of the streams
                float lo = Float.POSITIVE_INFINITY, hi = Float.NEGATIVE_INFINITY;
                boolean bad = false;
                for (int k = -1; k <= len; k++) {
                    Column c = world.cachedColumn(x + k * dx, z + k * dz);
                    lo = Math.min(lo, c.ground);
                    hi = Math.max(hi, c.ground);
                    bad |= c.water > Column.DRY || c.toWater < 2.0f || c.slope > 0.5f || c.peak == 2;
                }
                if (hi - lo > 2.0f || bad) continue;
                boolean moss = Math.max(s.wet, s.old) > 0.25 || kind == Kind.DARK;
                for (int k = 0; k < len; k++) {
                    int px = x + k * dx, pz = z + k * dz;
                    if (!inside(x0, z0, px, pz)) continue;
                    int g = ground.at(px, pz);
                    if (g == Detail.NONE) continue;
                    if (!open.at(px, g + 1, pz)) continue;
                    out.add(new Placed(px, g + 1, pz, axis(log, a)));
                    if (moss && unit(seed, px, pz, 15) < 0.55 && open.at(px, g + 2, pz)) out.add(new Placed(px, g + 2, pz, "minecraft:moss_carpet"));
                    // a mushroom beside it in the shade
                    if ((kind == Kind.DARK || s.old > 0.3f) && unit(seed, px, pz, 16) < 0.25) {
                        int sx = px + dz, sz = pz + dx;
                        if (inside(x0, z0, sx, sz)) {
                            int gs = ground.at(sx, sz);
                            if (gs != Detail.NONE && soil.at(sx, gs, sz) && open.at(sx, gs + 1, sz)) {
                                String m = unit(seed, px, pz, 17) < 0.7 ? "minecraft:brown_mushroom" : "minecraft:red_mushroom";
                                out.add(new Placed(sx, gs + 1, sz, m));
                            }
                        }
                    }
                }
                // the root end: the torn-up root plate, a mound of rooted dirt three high in the middle, and its pit
                int rx = x - dx, rz = z - dz;
                int[][] plate = {{0, 0, 3}, {dz, dx, 2}, {-dz, -dx, 2}, {-dx, -dz, 1}, {dz - dx, dx - dz, 1}, {-dz - dx, -dx - dz, 1}};
                for (int[] o : plate) {
                    int px = rx + o[0], pz = rz + o[1];
                    if (!inside(x0, z0, px, pz)) continue;
                    int g = ground.at(px, pz);
                    if (g == Detail.NONE) continue;
                    for (int y = g + 1; y <= g + o[2]; y++)
                        if (open.at(px, y, pz)) out.add(new Placed(px, y, pz, "minecraft:rooted_dirt"));
                }
            }
        // mushroom clusters in the dark woods
        for (int j = Math.floorDiv(z0, MUSHROOM_CELL) - 1; j <= Math.floorDiv(z0 + 15, MUSHROOM_CELL) + 1; j++)
            for (int i = Math.floorDiv(x0, MUSHROOM_CELL) - 1; i <= Math.floorDiv(x0 + 15, MUSHROOM_CELL) + 1; i++) {
                if (unit(seed, i, j, 30) > 0.45) continue;
                int x = i * MUSHROOM_CELL + (int) (MUSHROOM_CELL * unit(seed, i, j, 31));
                int z = j * MUSHROOM_CELL + (int) (MUSHROOM_CELL * unit(seed, i, j, 32));
                // (the dark woods' clusters, and fewer in the conifers)
                Wood w = stand(world, x, z).wood;
                if (w == null) continue;
                if (w.kind == Kind.DARK) {
                    // kept
                } else if (w.kind == Kind.CONIFER && unit(seed, i, j, 34) < 0.45) {
                    // kept
                } else continue;
                boolean red = unit(seed, i, j, 33) < 0.3;
                for (long k = 0; k < 8; k++) {
                    double a = unit(seed, i, j, 40 + k) * TAU;
                    double r = 3.0 * unit(seed, i, j, 50 + k);
                    int px = x + (int) Ops.round(r * RustTrig.cos(a)), pz = z + (int) Ops.round(r * RustTrig.sin(a));
                    if (!inside(x0, z0, px, pz)) continue;
                    Column c = world.cachedColumn(px, pz);
                    if (c.water > Column.DRY || c.peak == 2) continue;
                    int g = ground.at(px, pz);
                    if (g == Detail.NONE) continue;
                    if (soil.at(px, g, pz) && open.at(px, g + 1, pz))
                        out.add(new Placed(px, g + 1, pz, red ? "minecraft:red_mushroom" : "minecraft:brown_mushroom"));
                }
            }
    }
}
