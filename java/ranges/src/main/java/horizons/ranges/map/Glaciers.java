package horizons.ranges.map;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;

/**
 * Glaciers (port of continents/glaciers.rs; docs/small-scale.md item 2), built at decoration ({@link Detail}) on the
 * generated ground: the map's 4-block lattice can't hold a crevasse or a moraine's crest, and the ice is a body over
 * the ground, not the ground.
 *
 * <ul>
 *   <li>Valley glaciers lie in the heads and upper reaches of the cold ranges' glacial troughs: where a trough's floor
 *       lies over the glacier's line (ELA), a tongue of ice over the floor, its margin a little way up the walls,
 *       convex across, VALLEY0 thick at the snout to VALLEY2 at VALLEY3 blocks of height up the valley. The snout is
 *       lobed and steep. Packed ice with blue ice deep in it, snow on it over the snow line, grit near the snout.
 *   <li>Crevasses: slots across the flow, a block wide, CREVASSE0 apart, down to CREVASSE1 deep.
 *   <li>Moraines: a bank of gravel, cobble and andesite along the ice's edge.
 *   <li>A proglacial lake below each snout, its bed pale clay, a bank of moraine gravel where its rim is low.
 *   <li>Cirque glaciers: in each CIRQUE_CELL cell, the deepest shaded bowl over the glacier line holds a small glacier.
 * </ul>
 */
public final class Glaciers {
    private Glaciers() {}

    /** The glacier's line under the snow line (blocks), and its noise (blocks, period). */
    static final double ELA0 = 10.0, ELA1 = 10.0, ELA2 = 700.0;
    /** A valley glacier: its snout's thickness (and how much that varies), its thickness at most, the height over the
     * line it reaches that in. */
    static final double VALLEY0 = 7.0, VALLEY1 = 3.0, VALLEY2 = 16.0, VALLEY3 = 45.0;
    /** A valley glacier across its trough: the floor share at its margin, and how much a noise moves that. */
    static final double WIDTH0 = 0.72, WIDTH1 = 0.1;
    /** The snout's lobes: how far (blocks along the floor) a small noise moves the glacier's line. */
    static final double LOBE = 10.0;
    /** The ice's surface is the mean of the ground plus its depth over this radius (blocks). */
    static final double SMOOTH = 4.0;
    /** The trough floor share under which there is no valley ice. */
    static final double FLOOR0 = 0.45, FLOOR1 = 0.8;
    /** The ring (blocks) a trough's floor level is found on, for the glacier's line. */
    static final double FLOOR_RING = 24.0;
    /** The floor share is read up to WARP blocks off (a noise), so the ice's margin wanders. */
    static final double WARP = 14.0;
    /** Crevasses: their spacing along the flow, their depth at most. */
    static final double CREVASSE0 = 8.0, CREVASSE1 = 7.0;
    /** A moraine's crest: how far out from the ice, its half width, its height. */
    static final double MORAINE0 = 4.0, MORAINE1 = 2.5, MORAINE2 = 2.6;
    /** A cirque glacier: the bowl's depth it needs, its thickness at most, its radius (least and most), how far its
     * ice climbs the bowl's back. */
    static final double CIRQUE0 = 5.0, CIRQUE1 = 7.0, CIRQUE2A = 15.0, CIRQUE2B = 38.0, CIRQUE3 = 9.0;
    /** The cells a cirque is looked for in (blocks). */
    static final int CIRQUE_CELL = 112;
    /** A proglacial lake: its radius, how far below the snout its middle lies, how deep. */
    static final double LAKE0 = 11.0, LAKE1 = 13.0, LAKE2 = 3.0;
    /** The cells a snout is looked for in (blocks). */
    static final int SNOUT_CELL = 64;

    private static final double TAU = 2.0 * Math.PI;
    private static final double FRAC_PI_4 = Math.PI / 4.0;

    /** The ice at a column (Rust's {@code (f64, bool)}): its thickness over the ground (0 for none), and whether it is a
     * valley glacier's. */
    public record Ice(double t, boolean valley) {
        public static final Ice NONE = new Ice(0.0, false);
    }

    /** The glacier's line at a column. */
    public static double ela(World world, int x, int z, Column c) {
        return Surface.snowLine(c.temperature) - ELA0 + ELA1 * Ops.fbm(world.seed() ^ 0x61ACL, x, z, ELA2, 2);
    }

    /** The ice at a column. */
    public static Ice ice(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        return iceAt(world, x, z, c);
    }

    static Ice iceAt(World world, int x, int z, Column c) {
        double over = overLine(world, x, z, c);
        if (Double.isNaN(over)) return Ice.NONE;
        double t = valleyAt(world, x, z, c, over);
        if (t > 0.0) return new Ice(t, true);
        // a cirque glacier, tucked into its bowl
        if (over > 0.0 && c.trough < 0.15f) {
            t = cirqueIce(world, x, z, c);
            if (t > 0.0) return new Ice(t, false);
        }
        return Ice.NONE;
    }

    /** How far the ground stands over the glacier's line (NaN for None: well under it, or low or near the sea). */
    static double overLine(World world, int x, int z, Column c) {
        // (the cold country only: a high top in the temperate country has no ice)
        if (c.ground < 100.0f || c.toSea < 64.0f || Ecology.klass(c) > 1) return Double.NaN;
        double over = c.ground - ela(world, x, z, c);
        return over >= -12.0 ? over : Double.NaN;
    }

    /** The valley ice's depth a column would have on its own (0 off a trough's floor, under the line, in the warm, or
     * out past the tongue's margin). */
    static double depthAt(World world, int x, int z, Column c) {
        if (c.ground < 100.0f || c.toSea < 64.0f || Ecology.klass(c) > 1) return 0.0;
        long s = world.seed();
        double fx = x, fz = z;
        // the floor share read a little way off (a warp), so the margin wanders and never follows the map's cells
        double wx = WARP * Ops.perlin(s ^ 0x1CE5L, fx / 23.0, fz / 23.0);
        double wz = WARP * Ops.perlin(s ^ 0x1CE6L, fx / 23.0, fz / 23.0);
        double trough = world.cachedColumn(x + (int) Ops.round(wx), z + (int) Ops.round(wz)).trough;
        if (trough < FLOOR0) return 0.0;
        // the line, its lobes a small noise moving it along the floor (by the floor's fall)
        double fall = Ops.clamp(c.slope, 0.03, 0.4);
        double line = ela(world, x, z, c) - LOBE * fall * Ops.perlin(s ^ 0x1CE3L, fx / 13.0, fz / 13.0);
        if (c.ground < line) return 0.0;
        // (the floor the mean of the lowest three of the column and a ring FLOOR_RING round)
        double m0 = c.ground, m1 = Double.POSITIVE_INFINITY, m2 = Double.POSITIVE_INFINITY;
        for (int k = 0; k < 8; k++) {
            double a = k * FRAC_PI_4;
            double g = world.cachedColumn(x + (int) Ops.round(FLOOR_RING * RustTrig.cos(a)), z + (int) Ops.round(FLOOR_RING * RustTrig.sin(a))).ground;
            // (the lowest three, in order, as Rust's sort)
            if (g < m0) {
                m2 = m1;
                m1 = m0;
                m0 = g;
            } else if (g < m1) {
                m2 = m1;
                m1 = g;
            } else if (g < m2) {
                m2 = g;
            }
        }
        double over = (m0 + m1 + m2) / 3.0 - line;
        if (over < 0.0) return 0.0;
        double snout = VALLEY0 + VALLEY1 * Ops.perlin(s ^ 0x1CE4L, fx / 19.0, fz / 19.0);
        double core = snout + (VALLEY2 - snout) * Ops.smooth(0.0, VALLEY3, over);
        // across the trough: in full over its floor, thinning up its walls faster than they rise (convex across)
        double edge = WIDTH0 + WIDTH1 * Ops.perlin(s ^ 0x1CE1L, fx / 41.0, fz / 41.0)
                + 1.5 * WIDTH1 * Ops.perlin(s ^ 0x1CE2L, fx / 10.0, fz / 10.0);
        double across = Math.sqrt(Ops.smooth(edge, edge + 0.2, trough));
        if (across <= 0.0) return 0.0;
        return core * across;
    }

    /** A valley glacier's thickness on a trough's floor (0 for none): its surface the mean over SMOOTH blocks round of
     * the ground plus the ice's depth there, so the ice lies level over the ground's steps and thins to its edges. */
    static double valleyAt(World world, int x, int z, Column c, double over) {
        // (iced where it is itself or where most of its ring is: the stream's slot through the ice is roofed over)
        double d0 = depthAt(world, x, z, c);
        double sum = c.ground + d0;
        int iced = d0 >= 1.5 ? 1 : 0;
        for (int k = 0; k < 8; k++) {
            double a = k * FRAC_PI_4;
            int ex = x + (int) Ops.round(SMOOTH * RustTrig.cos(a)), ez = z + (int) Ops.round(SMOOTH * RustTrig.sin(a));
            Column e = world.cachedColumn(ex, ez);
            double d = depthAt(world, ex, ez, e);
            iced += d >= 1.5 ? 1 : 0;
            sum += e.ground + d;
            if (k == 3 && iced == 0) return 0.0;
        }
        if (d0 < 1.5 && iced < 6) return 0.0;
        double t = sum / 9.0 - c.ground;
        return t >= 2.0 ? Math.min(t, VALLEY2 + 2.0) : 0.0;
    }

    /** A valley glacier's thickness at a column (0 for none). */
    public static double valley(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        double o = overLine(world, x, z, c);
        return Double.isNaN(o) ? 0.0 : valleyAt(world, x, z, c, o);
    }

    /** The mean ground on a ring about x z, and how much it rises to the south over the north. */
    private static double[] ring(World world, int x, int z, double r) {
        double sum = 0.0, tilt = 0.0;
        for (int k = 0; k < 8; k++) {
            double a = k * FRAC_PI_4;
            double g = world.cachedColumn(x + (int) Ops.round(r * RustTrig.cos(a)), z + (int) Ops.round(r * RustTrig.sin(a))).ground;
            sum += g;
            tilt += g * RustTrig.sin(a);
        }
        return new double[] {sum / 8.0, tilt / (2.0 * r)};
    }

    /** A cirque: its bowl's middle, floor, radius. */
    private record Cirque(int x, int z, double floor, double r) {}

    private static final Object NOTHING = new Object();

    private record Key(long seed, int i, int j) {}

    private static final ThreadLocal<HashMap<Key, Object>> CIRQUES = ThreadLocal.withInitial(HashMap::new);

    /** The cirque in cell i j: its deepest shaded bowl over the line, off the troughs, if any (null). */
    private static Cirque cirque(World world, int i, int j) {
        Key key = new Key(world.seed(), i, j);
        HashMap<Key, Object> m = CIRQUES.get();
        Object q = m.get(key);
        if (q != null) return q == NOTHING ? null : (Cirque) q;
        Cirque found = findCirque(world, i, j);
        if (m.size() > 20_000) m.clear();
        m.put(key, found == null ? NOTHING : found);
        return found;
    }

    private static Cirque findCirque(World world, int i, int j) {
        int x0 = i * CIRQUE_CELL, z0 = j * CIRQUE_CELL;
        Column mid = world.cachedColumn(x0 + CIRQUE_CELL / 2, z0 + CIRQUE_CELL / 2);
        if (mid.ground < 100.0f || mid.ground < ela(world, x0, z0, mid) - 80.0) return null;
        double bestScore = 0.0;
        Cirque best = null;
        for (int z = z0 + 4; z < z0 + CIRQUE_CELL; z += 8)
            for (int x = x0 + 4; x < x0 + CIRQUE_CELL; x += 8) {
                Column c = world.cachedColumn(x, z);
                double over = overLine(world, x, z, c);
                if (Double.isNaN(over)) continue;
                if (over < 4.0 || c.trough > 0.1f || c.slope > 0.8f || c.water > Column.DRY) continue;
                // (a bowl: low against the near ring and the far one, its ring falling to the north: shaded)
                double[] far = ring(world, x, z, 26.0);
                double bowl = far[0] - c.ground;
                double shade = Ops.smooth(0.08, 0.35, far[1]);
                if (bowl < CIRQUE0 || shade <= 0.0 || ring(world, x, z, 12.0)[0] - c.ground < 2.0) continue;
                double score = bowl * shade;
                if (best == null || score > bestScore) {
                    double u = (double) (Ops.mix3(world.seed() ^ 0xC12EL, x, z) >>> 11) / (double) (1L << 53);
                    double big = Math.max(Ops.smooth(CIRQUE0, 3.0 * CIRQUE0, bowl), 0.3);
                    double r = CIRQUE2A + (CIRQUE2B - CIRQUE2A) * u * big;
                    bestScore = score;
                    best = new Cirque(x, z, c.ground, r);
                }
            }
        return best;
    }

    /** A cirque glacier's thickness at a column (0 for none): within its bowl's wobbling outline, not far up its back. */
    static double cirqueIce(World world, int x, int z, Column c) {
        int reach = (int) CIRQUE2B * 2;
        int i0 = Math.floorDiv(x - reach, CIRQUE_CELL), j0 = Math.floorDiv(z - reach, CIRQUE_CELL);
        int i1 = Math.floorDiv(x + reach, CIRQUE_CELL), j1 = Math.floorDiv(z + reach, CIRQUE_CELL);
        double best = 0.0;
        for (int j = j0; j <= j1; j++)
            for (int i = i0; i <= i1; i++) {
                Cirque q = cirque(world, i, j);
                if (q == null) continue;
                double dx = x - q.x, dz = z - q.z;
                if (Math.abs(dx) > 1.4 * q.r || Math.abs(dz) > 1.4 * q.r) continue;
                double a = Math.atan2(dz, dx);
                double wob = 1.0 + 0.3 * Ops.perlin(world.seed() ^ 0xC12FL, 2.5 * RustTrig.cos(a) + q.x / 31.0,
                        2.5 * RustTrig.sin(a) + q.z / 31.0);
                double d = Ops.hypot(dx, dz) / (q.r * wob);
                double rise = c.ground - q.floor;
                if (d >= 1.0 || Math.abs(rise) > CIRQUE3 || c.slope > 1.3f) continue;
                double t = (2.0 + (CIRQUE1 - 2.0) * (1.0 - d * d)) * (1.0 - Ops.smooth(0.5 * CIRQUE3, CIRQUE3, rise));
                best = Ops.max(best, t);
            }
        return best >= 2.0 ? best : 0.0;
    }

    /** A proglacial lake: its middle, radius, level (its water fills the blocks under it). */
    public record Lake(double x, double z, double r, int level) {
        /** Whether column x z is the lake's (before the cells beside the stream's other levels are left out). */
        boolean disc(long seed, int px, int pz) {
            double dx = px + 0.5 - x, dz = pz + 0.5 - z;
            double a = Math.atan2(dz, dx);
            double k = 1.0 + 0.25 * Ops.perlin(seed ^ 0x1A4EL, 3.0 * RustTrig.cos(a) + x / 97.0, 3.0 * RustTrig.sin(a) + z / 97.0);
            return Ops.hypot(dx, dz) < r * k;
        }
    }

    /** The stream's level at a column (its water fills the blocks under it), or Detail.NONE off the stream. */
    static int streamLevel(Column c) {
        return c.water > Column.DRY && c.toSea > 0.0f ? (int) Math.ceil(c.water) : Detail.NONE;
    }

    private static final int[][] SIDES = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}};

    /** Whether column x z is in the lake: in its disc, dry or the stream at its level, its ground not far over or under
     * the water, no ice on it, and no stream at another level beside it. */
    static boolean lakeCell(World world, Lake lake, int x, int z) {
        if (!lake.disc(world.seed(), x, z)) return false;
        Column c = world.cachedColumn(x, z);
        int l = streamLevel(c);
        if (l != Detail.NONE) {
            if (l != lake.level) return false;
        } else if (c.water > Column.DRY) {
            return false;
        } else {
            double g = c.ground;
            if (g > lake.level + 4.0 || g < lake.level - 5.0 || iceAt(world, x, z, c).t > 0.0) return false;
        }
        for (int[] d : SIDES) {
            Column e = world.cachedColumn(x + d[0], z + d[1]);
            if (e.water > Column.DRY && streamLevel(e) != lake.level) return false;
        }
        return true;
    }

    private static final ThreadLocal<HashMap<Key, Object>> SNOUTS = ThreadLocal.withInitial(HashMap::new);

    /** The snout found in cell i j and the lake below it (null for none). */
    private static Lake snout(World world, int i, int j) {
        Key key = new Key(world.seed(), i, j);
        HashMap<Key, Object> m = SNOUTS.get();
        Object l = m.get(key);
        if (l != null) return l == NOTHING ? null : (Lake) l;
        Lake found = findSnout(world, i, j);
        if (m.size() > 20_000) m.clear();
        m.put(key, found == null ? NOTHING : found);
        return found;
    }

    private static Lake findSnout(World world, int i, int j) {
        int x0 = i * SNOUT_CELL, z0 = j * SNOUT_CELL;
        Column mid = world.cachedColumn(x0 + SNOUT_CELL / 2, z0 + SNOUT_CELL / 2);
        if (mid.trough < 0.05f || mid.ground < ela(world, x0, z0, mid) - 60.0) return null;
        for (int z = z0; z < z0 + SNOUT_CELL; z += 4)
            for (int x = x0; x < x0 + SNOUT_CELL; x += 4) {
                Column c = world.cachedColumn(x, z);
                // (on a trough's floor, not a gorge: the lake lies on the flat below the snout)
                if (c.trough < 0.3f || c.slope > 0.3f) continue;
                int level = streamLevel(c);
                if (level == Detail.NONE) continue;
                double cx = c.currentX, cz = c.currentZ;
                double len = Ops.hypot(cx, cz);
                if (len < 1e-4 || iceAt(world, x, z, c).t > 0.0) continue;
                double dx = cx / len, dz = cz / len;
                if (!(valley(world, x - (int) Ops.round(dx * 6.0), z - (int) Ops.round(dz * 6.0)) > 0.0
                        || valley(world, x - (int) Ops.round(dx * 10.0), z - (int) Ops.round(dz * 10.0)) > 0.0)) continue;
                double r = LAKE0 * (0.75 + 0.5 * (double) (Ops.mix4(world.seed(), i, j, 0x1AL) >>> 11) / (double) (1L << 53));
                double lx = x + dx * LAKE1, lz = z + dz * LAKE1;
                // the lake's level: the stream's at its middle (or here)
                Column at = world.cachedColumn((int) lx, (int) lz);
                int l = streamLevel(at);
                return new Lake(lx, lz, r, l != Detail.NONE ? l : level);
            }
        return null;
    }

    /** The lakes whose reach touches the square x0..x1 z0..z1 (one a glacier: a snout's lake is dropped where a cell
     * before it, in the 3x3 about it, found one within 3 radii). */
    public static List<Lake> lakesNear(World world, int x0, int z0, int x1, int z1) {
        int pad = (int) (LAKE0 * 1.6 + LAKE1 + 2.0);
        List<Lake> out = new ArrayList<>();
        for (int j = Math.floorDiv(z0 - pad, SNOUT_CELL); j <= Math.floorDiv(z1 + pad, SNOUT_CELL); j++)
            for (int i = Math.floorDiv(x0 - pad, SNOUT_CELL); i <= Math.floorDiv(x1 + pad, SNOUT_CELL); i++) {
                Lake l = snout(world, i, j);
                if (l == null) continue;
                boolean earlier = false;
                search:
                for (int b = -1; b <= 1; b++)
                    for (int a = -1; a <= 1; a++) {
                        if (!(b < 0 || (b == 0 && a < 0))) continue;
                        Lake o = snout(world, i + a, j + b);
                        if (o != null && Ops.hypot(o.x - l.x, o.z - l.z) < 3.0 * Math.max(l.r, o.r)) {
                            earlier = true;
                            break search;
                        }
                    }
                if (!earlier) out.add(l);
            }
        return out;
    }

    private static final int[][] MAYBE = {{8, 8}, {-24, -24}, {40, -24}, {-24, 40}, {40, 40}};

    /** Whether a chunk may hold any glacier, moraine or lake (a quick test on its corners and middle). */
    private static boolean maybe(World world, int x0, int z0) {
        for (int[] d : MAYBE) {
            Column c = world.cachedColumn(x0 + d[0], z0 + d[1]);
            // (ice needs the cold country, class 1 or less; the class changes slowly)
            if (c.ground > 100.0f && Ecology.klass(c) <= 2 && c.ground > ela(world, x0 + d[0], z0 + d[1], c) - 40.0) return true;
        }
        return false;
    }

    private static Lake inLake(World world, List<Lake> lakes, int x, int z) {
        for (Lake l : lakes) if (lakeCell(world, l, x, z)) return l;
        return null;
    }

    private static final int PAD = 7;
    private static final int W = 16 + 2 * PAD;
    private static final double[] MORAINE_D = {2.0, 4.0, 6.5};

    /** The glaciers' blocks in the chunk at x0 z0: `top` (a column's ground's top block, NONE under water), `block`
     * (what a block is: 0 open, 1 water, 2 solid). */
    public static void build(World world, int x0, int z0, Detail.Ground top, Detail.Block block, List<Placed> out) {
        if (!maybe(world, x0, z0)) return;
        long seed = world.seed();
        List<Lake> lakes = lakesNear(world, x0, z0, x0 + 15, z0 + 15);
        // the valley ice over the chunk and PAD about it (for the moraines), once
        boolean[] vice = new boolean[W * W];
        boolean any = false;
        for (int k = 0; k < W * W; k++) {
            vice[k] = valley(world, x0 - PAD + k % W, z0 - PAD + k / W) > 0.0;
            any |= vice[k];
        }
        if (!any && lakes.isEmpty()) {
            // (no valley ice near: only the cirques)
            for (int lz = 0; lz < 16; lz++)
                for (int lx = 0; lx < 16; lx++) {
                    int x = x0 + lx, z = z0 + lz;
                    Column c = world.cachedColumn(x, z);
                    Ice ice = iceAt(world, x, z, c);
                    if (ice.t > 0.0) iceColumn(world, x, z, c, ice.t, ice.valley, top, block, out);
                }
            return;
        }
        for (int lz = 0; lz < 16; lz++)
            for (int lx = 0; lx < 16; lx++) {
                int x = x0 + lx, z = z0 + lz;
                Column c = world.cachedColumn(x, z);
                // a lake's cell: its bed and water (the bank above its water cut away)
                Lake l = inLake(world, lakes, x, z);
                if (l != null) {
                    lakeColumn(world, l, x, z, c, block, out);
                    continue;
                }
                Ice ice = iceAt(world, x, z, c);
                if (ice.t > 0.0) {
                    iceColumn(world, x, z, c, ice.t, ice.valley, top, block, out);
                    continue;
                }
                // a lake's rim, lower than its water: a bank of moraine gravel up to it
                int rim = Detail.NONE;
                boolean hasRim = false;
                for (int[] d : SIDES) {
                    Lake n = inLake(world, lakes, x + d[0], z + d[1]);
                    if (n != null && (!hasRim || n.level > rim)) {
                        rim = n.level;
                        hasRim = true;
                    }
                }
                if (hasRim) {
                    if (c.water <= Column.DRY) {
                        int g = top.at(x, z);
                        for (int y = g + 1; y < Math.min(rim, g + 12); y++)
                            if (block.at(x, y, z) != 2) out.add(new Placed(x, y, z, moraineBlock(seed, x, y, z)));
                    }
                    continue;
                }
                // a moraine along the ice's edge
                if (c.water > Column.DRY || c.toWater < 2.5f || c.slope > 1.4f) continue;
                double near = Double.POSITIVE_INFINITY;
                for (int k = 0; k < 12; k++) {
                    double a = k * TAU / 12.0;
                    for (double d : MORAINE_D) {
                        if (d >= near) break;
                        int vx = x + (int) Ops.round(d * RustTrig.cos(a)) - x0 + PAD, vz = z + (int) Ops.round(d * RustTrig.sin(a)) - z0 + PAD;
                        if (vx >= 0 && vx < W && vz >= 0 && vz < W && vice[vz * W + vx]) near = d;
                    }
                }
                if (near != Double.POSITIVE_INFINITY) {
                    double q = (near - MORAINE0) / MORAINE1;
                    double k = 1.0 - q * q;
                    double h = MORAINE2 * Ops.max(k, 0.0)
                            * Ops.max(0.75 + 0.5 * Ops.perlin(seed ^ 0x40BAL, x / 7.0, z / 7.0), 0.35);
                    int g = top.at(x, z);
                    if (g == Detail.NONE) continue;
                    int hi = g + (int) Ops.round(h);
                    for (int y = g + 1; y <= hi; y++)
                        if (block.at(x, y, z) == 0) out.add(new Placed(x, y, z, moraineBlock(seed, x, y, z)));
                    // (the ground's top under it, gravel too, so a low crest reads)
                    if (near <= MORAINE0 + MORAINE1) out.add(new Placed(x, g, z, moraineBlock(seed, x, g, z)));
                }
            }
    }

    static String moraineBlock(long seed, int x, int y, int z) {
        long v = (Ops.mix4(seed ^ 0x40BAL, x, y, z) >>> 40) % 10;
        return v <= 4 ? "minecraft:gravel" : v <= 7 ? "minecraft:cobblestone" : "minecraft:andesite";
    }

    private static void iceColumn(World world, int x, int z, Column c, double t, boolean valley, Detail.Ground top,
            Detail.Block block, List<Placed> out) {
        long seed = world.seed();
        double fx = x, fz = z;
        // the ground's top: under the stream's water where it runs (the ice takes the water's place)
        int g = top.at(x, z);
        if (g == Detail.NONE) {
            int y = (int) Math.ceil(c.water);
            while (block.at(x, y, z) != 2 && y > (int) c.water - 12) y--;
            g = y;
        }
        // (its surface a smooth height over the map's ground, not the blocks' own small roughness under it)
        double surface = c.ground + 1.0 + t;
        int hi = Math.max((int) Math.floor(surface) - 1, g + 1);
        double line = ela(world, x, z, c);
        boolean snowy = c.ground + t > Surface.snowLine(c.temperature) - 6.0
                + 6.0 * Ops.perlin(seed ^ 0x5A0EL, fx / 31.0, fz / 31.0);
        // a crevasse: across the flow, where the floor falls and the ice is thick
        int cut = hi + 1;
        if (valley && t >= 5.0) {
            double ax = (float) RustTrig.cos(c.aspect), az = (float) RustTrig.sin(c.aspect);
            double along = fx * ax + fz * az + 2.5 * Ops.perlin(seed ^ 0xC4E7L, fx / 17.0, fz / 17.0);
            double phase = Ops.remEuclid(along / CREVASSE0, 1.0);
            double field = Ops.perlin(seed ^ 0xC4E8L, fx / 40.0, fz / 40.0);
            if (phase < 1.0 / CREVASSE0 && field > 0.3 - 6.0 * c.slope) {
                double depth = Ops.max(Ops.min(CREVASSE1 * (0.5 + 0.5 * Ops.perlin(seed ^ 0xC4E9L, fx / 6.0, fz / 6.0)), t - 2.0), 2.0);
                cut = hi + 1 - (int) Ops.round(depth);
            }
        }
        // grit on the tongue near its snout (out of the snows)
        boolean grit = !snowy && c.ground < line + 6.0 && Ops.perlin(seed ^ 0x6417L, fx / 5.0, fz / 5.0) > 0.25;
        for (int y = g + 1; y <= hi; y++) {
            if (y >= cut) {
                // (the crevasse's air: its walls are the ice either side)
                if (block.at(x, y, z) == 1) out.add(new Placed(x, y, z, "minecraft:air"));
                continue;
            }
            if (block.at(x, y, z) == 2) continue;
            String b;
            if (y == cut - 1 && cut <= hi) b = blue(seed, fx, fz, hi, y + 3) ? "minecraft:blue_ice" : "minecraft:packed_ice";
            else if (y == hi && snowy) b = "minecraft:snow_block";
            else if (y == hi && grit) b = "minecraft:gravel";
            else if (blue(seed, fx, fz, hi, y)) b = "minecraft:blue_ice";
            else b = "minecraft:packed_ice";
            out.add(new Placed(x, y, z, b));
        }
    }

    private static boolean blue(long seed, double fx, double fz, int hi, int y) {
        return hi - y >= 3 && Ops.perlin(seed ^ 0xB1CEL, fx / 9.0 + y * 0.21, fz / 9.0) > -0.2;
    }

    private static void lakeColumn(World world, Lake lake, int x, int z, Column c, Detail.Block block, List<Placed> out) {
        double d = Ops.hypot(x + 0.5 - lake.x, z + 0.5 - lake.z) / lake.r;
        int depth = (int) Ops.round(LAKE2 * Ops.max(1.0 - d * d, 0.0)) + 1;
        int bed = lake.level - 1 - depth;
        // the bank over the water cut away, down from a little over the ground
        int g = (int) Math.ceil(c.ground) + 6;
        for (int y = g; y >= lake.level; y--)
            if (block.at(x, y, z) != 0) out.add(new Placed(x, y, z, "minecraft:air"));
        for (int y = bed + 1; y < lake.level; y++)
            if (block.at(x, y, z) != 1) out.add(new Placed(x, y, z, "minecraft:water"));
        // its bed pale clay (the stream's own bed where it runs deeper), and no hollow under it
        if (block.at(x, bed, z) != 1) {
            out.add(new Placed(x, bed, z, "minecraft:clay"));
            for (int y = bed - 1; y >= bed - 6; y--) {
                if (block.at(x, y, z) == 2) break;
                out.add(new Placed(x, y, z, "minecraft:gravel"));
            }
        }
    }

    /** For the scan: whether a point lies in a proglacial lake. */
    public static boolean inLake(World world, int x, int z) {
        for (Lake l : lakesNear(world, x, z, x, z)) if (lakeCell(world, l, x, z)) return true;
        return false;
    }
}
