package horizons.ranges.map;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;

/**
 * River detail (port of continents/rivers.rs; docs/small-scale.md item 6), built at decoration ({@link Detail}): what a
 * stream's bends, shallows and banks hold. The water itself is never moved.
 *
 * <ul>
 *   <li>Gravel bars on the inside of a bend: the bed raised near the inner bank, and the inner bank's ground gravel.
 *   <li>Riffles: where the current runs fast over a shallow bed, cobbles and stones on its bed under the water.
 *   <li>Driftwood: stripped logs stranded on the bars, along the flow.
 *   <li>Log jams: rare (a JAM0 cell, JAM2 of the time), on a small stream through a wood whose trees stand on both
 *       banks: a fallen tree of the banks' wood across the stream or slanting into it, its root plate on its bank;
 *       where the channel narrows or bends, two or three logs caught together.
 *   <li>Margin ice in the cold country: the water's top frozen along the bank on the south of a stream.
 * </ul>
 */
public final class Rivers {
    private Rivers() {}

    /** A bend: the turn of the current over BEND0 blocks downstream it needs; a bar lies within BEND2 of the bank. */
    static final double BEND0 = 5.0, BEND1 = 0.12, BEND2 = 2.5;
    /** Riffles: the current's speed they need (blocks a second), and the depth at most. */
    static final float RIFFLE0 = 0.55f, RIFFLE1 = 2.5f;
    /** Log jams: the cell (blocks), the stream's width at most, the share of cells with one, the grove both banks need,
     * and how far up and down the stream they need it. */
    static final int JAM0 = 96, JAM1 = 4;
    static final double JAM2 = 0.45;
    static final float JAM3 = 0.5f;
    static final int JAM4 = 10;

    /** A log jam: the stream column it lies across, the water's top there, the way across and down the flow, the
     * banks' distances either side, the banks' wood (its log), whether it is a pile. */
    private record Jam(int x, int z, int wt, int acrossX, int acrossZ, int alongX, int alongZ, int reach0, int reach1, String log,
            boolean pile, long seed) {}

    private static final Object NOTHING = new Object();

    private record Key(long seed, int i, int j) {}

    private static final ThreadLocal<HashMap<Key, Object>> JAMS = ThreadLocal.withInitial(HashMap::new);

    private static final int[][] AROUND = {{-1, -1}, {0, -1}, {1, -1}, {-1, 0}, {1, 0}, {-1, 1}, {0, 1}, {1, 1}};

    /** The log jam in cell i j, if any: its cell's find, unless a neighbouring cell's ranks above it and lies within a
     * cell of it. */
    private static Jam jam(World world, int i, int j) {
        Jam q = found(world, i, j);
        if (q == null) return null;
        long seed = world.seed();
        double own = unit(seed, i, j, 23);
        for (int[] d : AROUND) {
            if (unit(seed, i + d[0], j + d[1], 23) > own) {
                Jam p = found(world, i + d[0], j + d[1]);
                if (p != null && Math.max(Math.abs(p.x - q.x), Math.abs(p.z - q.z)) < JAM0) return null;
            }
        }
        return q;
    }

    private static Jam found(World world, int i, int j) {
        Key key = new Key(world.seed(), i, j);
        HashMap<Key, Object> m = JAMS.get();
        Object q = m.get(key);
        if (q != null) return q == NOTHING ? null : (Jam) q;
        Jam f = findJam(world, i, j);
        if (m.size() > 20_000) m.clear();
        m.put(key, f == null ? NOTHING : f);
        return f;
    }

    /** A stream column a jam may lie across: a small stream's, its banks dry and low. Its way across and its banks'
     * distances ({ax, az, a, b}), or null. */
    private static int[] jamSpot(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        if (!stream(c) || Ecology.klass(c) > 2) return null;
        int[] ac = across(world, x, z, c, JAM1);
        if (ac == null) return null;
        int a = ac[2], b = ac[3];
        if (a + b - 1 > JAM1) return null;
        Column ba = world.cachedColumn(x - a * ac[0], z - a * ac[1]);
        Column bb = world.cachedColumn(x + b * ac[0], z + b * ac[1]);
        return ba.water <= Column.DRY && bb.water <= Column.DRY && ba.ground <= c.water + 2.5f && bb.ground <= c.water + 2.5f ? ac : null;
    }

    private record Spot(double rank, int x, int z, int[] across, boolean pinch, float water) {}

    private static Jam findJam(World world, int i, int j) {
        long seed = world.seed();
        if (unit(seed, i, j, 20) > JAM2) return null;
        // (a stream near: one of the cell's sixteenths' middles within its reach of water)
        int q = JAM0 / 4;
        boolean near = false;
        for (int k = 0; k < 16 && !near; k++)
            near = world.cachedColumn(i * JAM0 + (k % 4) * q + q / 2, j * JAM0 + (k / 4) * q + q / 2).toWater < (float) q;
        if (!near) return null;
        // the spots, ranked by a hash with the narrows and bends first; the first few tried for a wood on both banks
        List<Spot> spots = new ArrayList<>();
        for (int z = j * JAM0 + 2; z < (j + 1) * JAM0 - 2; z += 3)
            for (int x = i * JAM0 + 2; x < (i + 1) * JAM0 - 2; x += 3) {
                int[] ac = jamSpot(world, x, z);
                if (ac == null) continue;
                Column c = world.cachedColumn(x, z);
                boolean pinch = ac[2] + ac[3] - 1 <= 2 || bend(world, x, z, c) != null;
                spots.add(new Spot(unit(seed, x, z, 21) + (pinch ? 1.0 : 0.0), x, z, ac, pinch, c.water));
            }
        spots.sort((p, o) -> Double.compare(o.rank, p.rank));
        for (int n = 0; n < Math.min(6, spots.size()); n++) {
            Spot sp = spots.get(n);
            int x = sp.x, z = sp.z;
            int[] across = sp.across;
            int a = across[2], b = across[3];
            // (not in or by a geothermal patch: its trees are cleared there)
            if (Detail.geoNear(world, x, z) && !Geothermal.sitesNear(world, x, z).isEmpty()) continue;
            String log = wooded(world, x, z, across[0], across[1], a, b);
            if (log == null) continue;
            // (and the wood along the stream either way, not a grove's edge or a clump)
            int alongX = across[1], alongZ = across[0];
            boolean all = true;
            for (int o : new int[] {-JAM4, JAM4}) {
                if (!(grove(world, x, z, alongX, alongZ, across, o, -1, a + 2) && grove(world, x, z, alongX, alongZ, across, o, 1, b + 2))) {
                    all = false;
                    break;
                }
            }
            if (!all) continue;
            long s = Ops.mix4(seed, i, j, 0x7AL);
            return new Jam(x, z, (int) Math.ceil(sp.water) - 1, across[0], across[1], alongX, alongZ, a, b, log,
                    sp.pinch && Long.remainderUnsigned(s, 5) < 3, s);
        }
        return null;
    }

    private static boolean grove(World world, int x, int z, int alongX, int alongZ, int[] across, int o, int s, int d) {
        Ecology.Stand st = Ecology.stand(world, x + o * alongX + s * d * across[0], z + o * alongZ + s * d * across[1]);
        return st.grove >= JAM3 && !st.burnt;
    }

    /** A log's name with its axis ('x' or 'z'), stripped (weathered, its bark gone) or not. */
    private static String logName(String log, boolean stripped, char axis) {
        String wood = log.startsWith("minecraft:") ? log.substring(10) : log;
        return "minecraft:" + (stripped ? "stripped_" : "") + wood + "[axis=" + axis + "]";
    }

    /** One log of a jam, across the stream from `from` to `to`, `off` blocks down the flow and slanting a block further
     * down it every `slant` blocks, `lift` over the water's top block: its columns {x, z, lift}. */
    private static List<int[]> trunk(Jam q, int from, int to, int off, int slant, int lift) {
        int step = to >= from ? 1 : -1;
        List<int[]> v = new ArrayList<>();
        boolean hasPrev = false;
        int prev = 0;
        int d = from;
        while (true) {
            int k = Math.abs(d - from);
            int o = off + (slant != 0 ? k / Math.abs(slant) * Integer.signum(slant) : 0);
            // (at a jog the log's last column carried over too, so the log stays joined along its side)
            if (hasPrev && prev != o) v.add(new int[] {q.x + d * q.acrossX + prev * q.alongX, q.z + d * q.acrossZ + prev * q.alongZ, lift});
            v.add(new int[] {q.x + d * q.acrossX + o * q.alongX, q.z + d * q.acrossZ + o * q.alongZ, lift});
            prev = o;
            hasPrev = true;
            if (d == to) break;
            d += step;
        }
        return v;
    }

    private record Log(List<int[]> cols, String name) {}

    /** The log jams' blocks in the chunk at x0 z0. */
    private static void jams(World world, int x0, int z0, Detail.Ground ground, Detail.Block block, List<Placed> out) {
        int pad = JAM1 + 6;
        for (int j = Math.floorDiv(z0 - pad, JAM0); j <= Math.floorDiv(z0 + 15 + pad, JAM0); j++)
            for (int i = Math.floorDiv(x0 - pad, JAM0); i <= Math.floorDiv(x0 + 15 + pad, JAM0); i++) {
                Jam q = jam(world, i, j);
                if (q == null) continue;
                if (Math.abs(q.x - x0 - 8) > 8 + pad || Math.abs(q.z - z0 - 8) > 8 + pad) continue;
                char axis = q.acrossX == 1 ? 'x' : 'z';
                // the fallen tree: its root end on one bank's first dry column, across to the far bank's (or one out);
                // or, a time in three, slanting into the stream from its bank and ending in the water
                int root = Long.remainderUnsigned(r(q, 1), 2) == 0 ? -1 : 1;
                int near = root < 0 ? q.reach0 : q.reach1, far = root < 0 ? q.reach1 : q.reach0;
                boolean into = !q.pile && Long.remainderUnsigned(r(q, 2), 3) == 0;
                int from = root * near;
                int to = into ? -root * Math.max(far - 2, 0) : -root * (far + (int) Long.remainderUnsigned(r(q, 4), 2));
                int k5 = (int) Long.remainderUnsigned(r(q, 5), 6);
                int slant = into ? (k5 % 2 == 0 ? 2 : -2) : k5 <= 1 ? 0 : k5 == 2 ? 2 : k5 == 3 ? -2 : k5 == 4 ? 3 : -3;
                // (an old one, weathered: stripped, and its root plate mostly gone)
                boolean old = Long.remainderUnsigned(r(q, 7), 4) == 0;
                List<Log> logs = new ArrayList<>();
                logs.add(new Log(trunk(q, from, to, 0, slant, 1), logName(q.log, old, axis)));
                if (q.pile) {
                    // a second log caught against it on its upstream side; perhaps a third on the two, along the flow
                    int back = -root * (far + (int) Long.remainderUnsigned(r(q, 8), 2));
                    int reach = back + root * Math.max(q.reach0 + q.reach1 - 2, 1);
                    logs.add(new Log(trunk(q, back, reach, -1, 0, 1), logName(q.log, Long.remainderUnsigned(r(q, 9), 2) == 0, axis)));
                    if (Long.remainderUnsigned(r(q, 10), 2) == 0) {
                        int d = (int) Long.remainderUnsigned(r(q, 11), 3) - 1;
                        char a2 = axis == 'x' ? 'z' : 'x';
                        List<int[]> top = new ArrayList<>();
                        for (int o = -1; o <= 0; o++) top.add(new int[] {q.x + d * q.acrossX + o * q.alongX, q.z + d * q.acrossZ + o * q.alongZ, 2});
                        logs.add(new Log(top, logName(q.log, Long.remainderUnsigned(r(q, 12), 2) == 0, a2)));
                    }
                }
                // on the tree: moss, or leaf litter, or (a fresh fall) its crown's leaves at its far end
                String leaves = q.log.replace("_log", "_leaves") + "[persistent=true]";
                long cover = Long.remainderUnsigned(r(q, 13), 3);
                for (int n = 0; n < logs.size(); n++) {
                    List<int[]> cols = logs.get(n).cols;
                    String name = logs.get(n).name;
                    for (int k = 0; k < cols.size(); k++) {
                        int x = cols.get(k)[0], z = cols.get(k)[1], lift = cols.get(k)[2];
                        if (!inside(x0, z0, x, z)) continue;
                        int y = q.wt + lift;
                        if (!stream(world.cachedColumn(x, z))) {
                            // a bank: the log rests on it (a block up where the bank stands a block over the water), or
                            // runs into it
                            int g = ground.at(x, z);
                            if (g == Detail.NONE) continue;
                            if (g >= y) {
                                if (lift == 1 && g == y) y = g + 1;
                                else continue;
                            }
                            if (g < y - 2) continue;
                        }
                        if (block.at(x, y, z) != 0) continue;
                        out.add(new Placed(x, y, z, name));
                        if (n == 0 && block.at(x, y + 1, z) == 0) {
                            double u = unit(q.seed, x, z, 22);
                            if (cover == 0 && u < 0.5) out.add(new Placed(x, y + 1, z, "minecraft:moss_carpet"));
                            else if (cover == 1 && u < 0.3) out.add(new Placed(x, y + 1, z, "minecraft:leaf_litter[facing=north,segment_amount=3]"));
                            else if (cover == 2 && !into && !old && k + 2 >= cols.size()) out.add(new Placed(x, y + 1, z, leaves));
                        }
                    }
                }
                // the root plate on the root end's bank: rooted dirt two high, a column out past the log
                if (!old || Long.remainderUnsigned(r(q, 14), 2) == 0) {
                    int d = from + root;
                    int x = q.x + d * q.acrossX, z = q.z + d * q.acrossZ;
                    if (inside(x0, z0, x, z) && !stream(world.cachedColumn(x, z))) {
                        int g = ground.at(x, z);
                        if (g != Detail.NONE && g <= q.wt + 2)
                            for (int y = g + 1; y <= g + 2; y++)
                                if (block.at(x, y, z) == 0) out.add(new Placed(x, y, z, "minecraft:rooted_dirt"));
                    }
                }
            }
    }

    private static long r(Jam q, long k) {
        return Ops.mix(q.seed, k);
    }

    private static boolean inside(int x0, int z0, int x, int z) {
        return x >= x0 && x < x0 + 16 && z >= z0 && z < z0 + 16;
    }

    static double unit(long seed, int x, int z, long salt) {
        return (double) (Ops.mix4(seed ^ 0x41E4L, x, z, salt) >>> 11) / (double) (1L << 53);
    }

    static boolean stream(Column c) {
        return c.water > Column.DRY && c.channel != -1 && c.toSea > 0.0f && c.water > 64.0f;
    }

    /** The turn of the stream at a column: {how much, the inner side's unit vector x, z}, if it bends (else null). */
    private static double[] bend(World world, int x, int z, Column c) {
        double ux = c.currentX, uz = c.currentZ;
        double l = Ops.hypot(ux, uz);
        if (l < 1e-3) return null;
        double dx = ux / l, dz = uz / l;
        Column d = world.cachedColumn(x + (int) Ops.round(dx * BEND0), z + (int) Ops.round(dz * BEND0));
        double vx = d.currentX, vz = d.currentZ;
        double m = Ops.hypot(vx, vz);
        if (!stream(d) || m < 1e-3) return null;
        double cross = dx * vz / m - dz * vx / m;
        if (!(Math.abs(cross) > BEND1)) return null;
        double s = Math.signum(cross);
        return new double[] {Math.abs(cross), -dz * s, dx * s};
    }

    private static final int[][] FIVE = {{0, 0}, {15, 0}, {0, 15}, {15, 15}, {8, 8}};

    /** The river detail's blocks in the chunk at x0 z0: `block` (0 open, 1 water, 2 solid), `ground` (a dry column's
     * ground's top block). */
    public static void build(World world, int x0, int z0, Detail.Ground ground, Detail.Block block, List<Placed> out) {
        long seed = world.seed();
        // (no stream near the chunk: nothing to do)
        boolean near = false;
        for (int[] d : FIVE) near |= world.cachedColumn(x0 + d[0], z0 + d[1]).toWater < 24.0f;
        if (!near) return;
        jams(world, x0, z0, ground, block, out);
        for (int lz = 0; lz < 16; lz++)
            for (int lx = 0; lx < 16; lx++) {
                int x = x0 + lx, z = z0 + lz;
                Column c = world.cachedColumn(x, z);
                if (!stream(c)) continue;
                // the surface and the bed (the first solid block down)
                int wt = (int) Math.ceil(c.water) - 1;
                if (block.at(x, wt, z) != 1) continue;
                int bed = wt;
                while (bed > wt - 12 && block.at(x, bed, z) == 1) bed--;
                int depth = wt - bed;
                float speed = (float) Math.hypot(c.currentX, c.currentZ);
                boolean cold = Ecology.klass(c) <= 1 && !Ecology.stand(world, x, z).snowy;
                // margin ice: the bank to the south stands over the water (it shades the margin)
                if (cold) {
                    Column s = world.cachedColumn(x, z + 1);
                    if (!stream(s) && s.water <= Column.DRY && s.ground > c.water + 0.8f && unit(seed, x, z, 1) < 0.85) {
                        out.add(new Placed(x, wt, z, "minecraft:ice"));
                        // (and a second block out where the bank is high, leaving the stream's middle open)
                        Column n = world.cachedColumn(x, z - 1);
                        Column nn = world.cachedColumn(x, z - 2);
                        if (s.ground > c.water + 2.0f && stream(n) && stream(nn) && unit(seed, x, z, 2) < 0.6 && inside(x0, z0, x, z - 1)
                                && block.at(x, wt, z - 1) == 1) out.add(new Placed(x, wt, z - 1, "minecraft:ice"));
                    }
                }
                // a gravel bar: near the inner bank of a bend
                double[] bend = bend(world, x, z, c);
                if (bend != null) {
                    double turn = bend[0], ix = bend[1], iz = bend[2];
                    int toBank = 0;
                    for (int d = 1; d <= 3; d++) {
                        Column b = world.cachedColumn(x + (int) Ops.round(ix * d), z + (int) Ops.round(iz * d));
                        if (!stream(b)) {
                            toBank = d;
                            break;
                        }
                    }
                    boolean bar = Ops.perlin(seed ^ 0x6A4BL, x / 9.0, z / 9.0) > -0.2;
                    if (toBank != 0 && bar && toBank <= BEND2 + 2.0 * turn) {
                        int d = toBank;
                        // (the bed raised where the water is deep enough to keep a block over it)
                        if (depth >= 2) for (int y = bed + 1; y < wt; y++) out.add(new Placed(x, y, z, "minecraft:gravel"));
                        if (block.at(x, bed, z) == 2) out.add(new Placed(x, bed, z, "minecraft:gravel"));
                        // the bar's dry head: the inner bank's ground gravel up from the water, and driftwood on it
                        for (int k = 1; k <= 4; k++) {
                            int bx = x + (int) Ops.round(ix * (d + k - 1)), bz = z + (int) Ops.round(iz * (d + k - 1));
                            if (!inside(x0, z0, bx, bz)) continue;
                            Column bc = world.cachedColumn(bx, bz);
                            if (stream(bc) || bc.water > Column.DRY || bc.ground > c.water + 2.5f) continue;
                            int g = ground.at(bx, bz);
                            if (g == Detail.NONE) continue;
                            if (g > wt + 2) continue;
                            out.add(new Placed(bx, g, bz, "minecraft:gravel"));
                            if (k == 1 && unit(seed, bx, bz, 3) < 0.05 && block.at(bx, g + 1, bz) == 0) {
                                // a stripped log along the flow, two or three long, as far as the chunk and the bank allow
                                double fx = c.currentX, fz = c.currentZ;
                                boolean spruce = c.temperature < -0.1f;
                                boolean alongX = Math.abs(fx) > Math.abs(fz);
                                int ax = alongX ? 1 : 0, az = alongX ? 0 : 1;
                                String name = spruce ? (alongX ? "minecraft:stripped_spruce_log[axis=x]" : "minecraft:stripped_spruce_log[axis=z]")
                                        : (alongX ? "minecraft:stripped_oak_log[axis=x]" : "minecraft:stripped_oak_log[axis=z]");
                                int n = 2 + (unit(seed, bx, bz, 4) < 0.5 ? 1 : 0);
                                for (int s = 0; s < n; s++) {
                                    int lx2 = bx + s * ax, lz2 = bz + s * az;
                                    if (!inside(x0, z0, lx2, lz2)) break;
                                    Column lc = world.cachedColumn(lx2, lz2);
                                    if (lc.water > Column.DRY) break;
                                    int lg = ground.at(lx2, lz2);
                                    if (lg == Detail.NONE) break;
                                    if (lg != g || block.at(lx2, lg + 1, lz2) != 0) break;
                                    out.add(new Placed(lx2, lg + 1, lz2, name));
                                }
                            }
                        }
                        continue;
                    }
                }
                // a riffle: fast and shallow, cobbles on the bed and stones standing under the water
                if (speed > RIFFLE0 && (float) depth <= RIFFLE1 + 0.5f && depth >= 1) {
                    double r = Ops.perlin(seed ^ 0x41FFL, x / 4.0, z / 4.0);
                    if (r > -0.1 && block.at(x, bed, z) == 2) {
                        out.add(new Placed(x, bed, z, unit(seed, x, z, 5) < 0.4 ? "minecraft:mossy_cobblestone" : "minecraft:cobblestone"));
                        if (r > 0.3 && wt - (bed + 1) >= 1)
                            out.add(new Placed(x, bed + 1, z, unit(seed, x, z, 6) < 0.5 ? "minecraft:cobblestone" : "minecraft:stone"));
                    }
                }
            }
    }

    private static final int[][] ICE_PROBES = {{0, 0}, {16, 0}, {-16, 0}, {0, 16}, {0, -16}};

    /** For the scan: what river detail a stream column may hold, from the map alone ("bar", "riffle", "ice"), and the
     * log jam in the cell about it ("jam" at its column); null for none. */
    public static String site(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        if (!stream(c)) return null;
        Jam q = jam(world, Math.floorDiv(x, JAM0), Math.floorDiv(z, JAM0));
        if (q != null && Math.abs(q.x - x) <= 2 && Math.abs(q.z - z) <= 2) return "jam";
        float depth = c.water - c.bottom;
        // (a stream two blocks wide or more, on its own: not under a glacier)
        if (!stream(world.cachedColumn(x + 1, z)) && !stream(world.cachedColumn(x - 1, z))
                || !stream(world.cachedColumn(x, z + 1)) && !stream(world.cachedColumn(x, z - 1)))
            return null;
        for (int[] d : ICE_PROBES) if (Glaciers.ice(world, x + d[0], z + d[1]).t() > 0.0) return null;
        boolean cold = Ecology.klass(c) <= 1 && !Ecology.stand(world, x, z).snowy;
        if (cold && c.temperature < -0.25f) {
            Column s = world.cachedColumn(x, z + 1);
            if (!stream(s) && s.water <= Column.DRY && s.ground > c.water + 3.0f) return "ice";
        }
        double[] b = bend(world, x, z, c);
        if (b != null && b[0] > 0.3 && depth >= 2.0f) return "bar";
        float speed = (float) Math.hypot(c.currentX, c.currentZ);
        return speed > RIFFLE0 + 0.2f && depth <= RIFFLE1 && depth >= 2.0f ? "riffle" : null;
    }

    /** For the scan: why stream columns fail a jam (no current or too wide, a bank wet or high, no wood on both banks;
     * and those that pass), as counts. */
    public static void jamStats(World world, int x, int z, long[] n) {
        Column c = world.cachedColumn(x, z);
        if (!stream(c)) return;
        n[0]++;
        int[] ac = across(world, x, z, c, JAM1);
        if (ac == null) {
            n[1]++;
            return;
        }
        if (ac[2] + ac[3] - 1 > JAM1) n[1]++;
        else if (jamSpot(world, x, z) == null) n[2]++;
        else if (wooded(world, x, z, ac[0], ac[1], ac[2], ac[3]) == null) n[3]++;
        else n[4]++;
    }

    /** For the scan: the log jams in the cells i0..i1 j0..j1: {x, z} each. */
    public static List<int[]> jamsIn(World world, int i0, int j0, int i1, int j1) {
        List<int[]> v = new ArrayList<>();
        for (int j = j0; j < j1; j++)
            for (int i = i0; i < i1; i++) {
                Jam q = jam(world, i, j);
                if (q != null) v.add(new int[] {q.x, q.z});
            }
        return v;
    }

    /** A stream column's way across the flow (on the nearer axis) and its banks' distances either side (the first dry
     * column), if both lie within `max`: {ax, az, a, b}, or null. */
    static int[] across(World world, int x, int z, Column c, int max) {
        double ux = c.currentX, uz = c.currentZ;
        if (Ops.hypot(ux, uz) < 1e-3) return null;
        int ax = Math.abs(ux) > Math.abs(uz) ? 0 : 1, az = Math.abs(ux) > Math.abs(uz) ? 1 : 0;
        int a = side(world, x, z, ax, az, -1, max);
        if (a == 0) return null;
        int b = side(world, x, z, ax, az, 1, max);
        if (b == 0) return null;
        return new int[] {ax, az, a, b};
    }

    private static int side(World world, int x, int z, int ax, int az, int s, int max) {
        for (int d = 1; d <= max; d++) if (!stream(world.cachedColumn(x + s * d * ax, z + s * d * az))) return d;
        return 0;
    }

    private static final String[] NOT_WOODS = {"plains", "meadow", "savanna"};

    /** The wood standing on both banks of a stream (its log), if it is a wood (else null). */
    static String wooded(World world, int x, int z, int ax, int az, int a, int b) {
        String log = null;
        for (int side = 0; side < 2; side++) {
            int s = side == 0 ? -1 : 1, d = side == 0 ? a : b;
            for (int k : new int[] {1, 3}) {
                Ecology.Stand st = Ecology.stand(world, x + s * (d + k) * ax, z + s * (d + k) * az);
                if (st.biome < 0) return null;
                String name = Ecology.NAMES[st.biome];
                boolean open = false;
                for (String w : NOT_WOODS) open |= name.contains(w);
                if (st.grove < JAM3 || st.burnt || st.stony || open) return null;
                if (log == null) {
                    Forest.Wood w = Forest.wood(name);
                    if (w != null) log = w.log();
                }
            }
        }
        return log;
    }

    /** For the scan: the streams' length (km) in x0..x1 z0..z1, from a sample every 4 blocks: all of them, the small
     * ones, and the small ones through a wood; and the log jams lying there (the double array's last entry). */
    public static double[] jamSurvey(World world, int x0, int z0, int x1, int z1) {
        double[] km = new double[4];
        for (int z = z0; z < z1; z += 4)
            for (int x = x0; x < x1; x += 4) {
                Column c = world.cachedColumn(x, z);
                if (!stream(c)) continue;
                int[] ac = across(world, x, z, c, 24);
                if (ac == null) ac = new int[] {1, 0, 12, 13};
                int w = ac[2] + ac[3] - 1;
                km[0] += 16.0 / w / 1e3;
                if (w <= JAM1) {
                    km[1] += 16.0 / w / 1e3;
                    if (wooded(world, x, z, ac[0], ac[1], ac[2], ac[3]) != null) km[2] += 16.0 / w / 1e3;
                }
            }
        km[3] = jamsIn(world, Math.floorDiv(x0, JAM0), Math.floorDiv(z0, JAM0), Math.floorDiv(x1, JAM0), Math.floorDiv(z1, JAM0)).size();
        return km;
    }
}
