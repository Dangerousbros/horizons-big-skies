package horizons.ranges.map;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;

/**
 * Scree cones (port of continents/scree.rs; docs/small-scale.md item 4), built at decoration ({@link Detail}): the
 * fans of fallen rock at the feet of the walls and gullies, each standing up against its wall.
 *
 * <p>In each CELL cell the wall or gully foot with the most rise over it (RISE0 at least within RISE1 blocks, looked
 * for on a STEP-block grid, on level ground: TOE) takes a cone: its apex up against the wall, CONE0 of the rise over
 * the foot (CONE1 at most), its face falling at the scree's slope (CONE2 a block) out to CONE3..CONE4 blocks from the
 * foot, wider down the fall line than across it. Gravel, andesite, cobble and tuff on its face, the country's rock in
 * it, and a few big blocks rolled out past its toe.
 */
public final class Scree {
    private Scree() {}

    static final int CELL = 24;
    /** The grid (blocks) a cell's feet are looked for on. */
    static final int STEP = 4;
    /** The rise over a foot a cone needs, and the foot's slope at most. */
    static final double RISE0 = 8.0, RISE1 = 6.0;
    static final float RISE2 = 0.35f;
    /** A cone: its apex over the foot (a share of the rise, at most), its face's fall a block, its reach. */
    static final double CONE0 = 0.6, CONE1 = 13.0, CONE2 = 0.75, CONE3 = 6.0, CONE4 = 20.0;
    /** The ground out from a foot (blocks from it, away from the wall) that must lie within TOE1 blocks of its level. */
    static final double[] TOE0 = {6.0, 11.0, 16.0};
    static final float TOE1 = 3.0f;
    /** The rise a grid step round a foot must show before the ring about it is looked at. */
    static final float PRE = 4.0f;
    /** How far into the wall the apex sits (blocks). */
    static final double APEX_IN = 2.5;

    private static final double TAU = 2.0 * Math.PI;

    private record Cone(double x, double z, double base, double h, double r, double dirX, double dirZ, long seed) {
        /** The cone's face over column x z (an absolute height), or NaN off it. */
        double face(int px, int pz) {
            double dx = px + 0.5 - x, dz = pz + 0.5 - z;
            // (a fan: out down the fall line further than across it; behind the apex it is the wall's)
            double along = dx * dirX + dz * dirZ;
            double across = -dx * dirZ + dz * dirX;
            double a = Ops.max(along, 0.0), b = 1.5 * across, c = 1.5 * Ops.min(along, 0.0);
            double d = Math.sqrt(a * a + b * b + c * c);
            double lump = 0.1 * Ops.perlin(seed, px / 3.0, pz / 3.0) + 0.08 * Ops.perlin(seed ^ 1L, px / 9.0, pz / 9.0);
            double k = 1.0 - d / r + lump;
            // (the face concave, as scree lies: steep under the apex, flattening to the toe)
            return k > 0.0 ? base + h * Math.pow(Ops.min(k, 1.0), 1.4) : Double.NaN;
        }
    }

    static double unit(long seed, int i, int j, long salt) {
        return (double) (Ops.mix4(seed ^ 0x5C4EEL, i, j, salt) >>> 11) / (double) (1L << 53);
    }

    /** The rise over a column and the way to the highest ground: {rise, toward x, toward z}. */
    private static double[] rise(World world, int x, int z, Column c) {
        double best = Double.NEGATIVE_INFINITY, bx = 1.0, bz = 0.0;
        for (int k = 0; k < 12; k++) {
            double a = k * TAU / 12.0;
            double dx = RustTrig.cos(a), dz = RustTrig.sin(a);
            Column e = world.cachedColumn(x + (int) Ops.round(RISE1 * dx), z + (int) Ops.round(RISE1 * dz));
            double r = e.ground - c.ground;
            if (r > best) {
                best = r;
                bx = dx;
                bz = dz;
            }
        }
        return new double[] {best, bx, bz};
    }

    private static final Object NOTHING = new Object();

    private record Key(long seed, int i, int j) {}

    private static final ThreadLocal<HashMap<Key, Object>> CONES = ThreadLocal.withInitial(HashMap::new);

    private static Cone cone(World world, int i, int j) {
        Key key = new Key(world.seed(), i, j);
        HashMap<Key, Object> m = CONES.get();
        Object c = m.get(key);
        if (c != null) return c == NOTHING ? null : (Cone) c;
        Cone found = find(world, i, j);
        if (m.size() > 40_000) m.clear();
        m.put(key, found == null ? NOTHING : found);
        return found;
    }

    private static final int[][] NEAR = {{-1, -1}, {0, -1}, {1, -1}, {-1, 0}, {1, 0}, {-1, 1}, {0, 1}, {1, 1}};

    private static Cone find(World world, int i, int j) {
        long seed = world.seed();
        double bestR = 0.0, tx = 0.0, tz = 0.0;
        int bx = 0, bz = 0;
        Column bc = null;
        int ox = (int) (STEP * unit(seed, i, j, 0)), oz = (int) (STEP * unit(seed, i, j, 1));
        for (int z = j * CELL + oz % STEP; z < (j + 1) * CELL; z += STEP)
            for (int x = i * CELL + ox % STEP; x < (i + 1) * CELL; x += STEP) {
                Column c = world.cachedColumn(x, z);
                // (none on a volcano's cone, peaks.rs)
                if (c.water > Column.DRY || c.peak == 2 || c.ground < Ecology.SEA + 2.0f || c.slope > RISE2 || c.toWater < 3.0f
                        || c.toSea < 8.0f) continue;
                // (no wall within reach: no ground a grid step round two blocks over this)
                float near = Float.NEGATIVE_INFINITY;
                for (int[] d : NEAR) near = Math.max(near, world.cachedColumn(x + d[0] * STEP, z + d[1] * STEP).ground);
                if (near < c.ground + PRE) continue;
                double[] rt = rise(world, x, z, c);
                double r = rt[0];
                if (r < RISE0 || bc != null && r <= bestR) continue;
                // (a foot on level ground: the toe's way out from the wall no lower than TOE1 under it)
                boolean level = true;
                for (double d : TOE0) {
                    Column e = world.cachedColumn(x - (int) Ops.round(d * rt[1]), z - (int) Ops.round(d * rt[2]));
                    if (!(e.ground >= c.ground - TOE1 && e.ground <= c.ground + TOE1)) {
                        level = false;
                        break;
                    }
                }
                if (level) {
                    bestR = r;
                    bx = x;
                    bz = z;
                    tx = rt[1];
                    tz = rt[2];
                    bc = c;
                }
            }
        if (bc == null) return null;
        if (Glaciers.ice(world, bx, bz).t() > 0.0 || Detail.geoNear(world, bx, bz) && Geothermal.at(world, bx, bz) != null) return null;
        double k = 0.8 + 0.4 * unit(seed, i, j, 40);
        double h = Ops.min(CONE0 * bestR * k, CONE1);
        return new Cone(bx + 0.5 + APEX_IN * tx, bz + 0.5 + APEX_IN * tz, bc.ground, h, Ops.clamp(h / CONE2 + APEX_IN, CONE3, CONE4),
                -tx, -tz, Ops.mix4(seed, i, j, 0x5CL));
    }

    /** The scree cones' blocks in the chunk at x0 z0. */
    public static void build(World world, int x0, int z0, Detail.Ground ground, Detail.Test open, List<Placed> out) {
        int pad = (int) CONE4 + 4;
        List<Cone> cones = new ArrayList<>();
        for (int j = Math.floorDiv(z0 - pad, CELL); j <= Math.floorDiv(z0 + 15 + pad, CELL); j++)
            for (int i = Math.floorDiv(x0 - pad, CELL); i <= Math.floorDiv(x0 + 15 + pad, CELL); i++) {
                Cone c = cone(world, i, j);
                if (c != null) cones.add(c);
            }
        if (cones.isEmpty()) return;
        long seed = world.seed();
        for (int lz = 0; lz < 16; lz++)
            for (int lx = 0; lx < 16; lx++) {
                int x = x0 + lx, z = z0 + lz;
                double face = Double.NaN;
                for (Cone cn : cones) {
                    double f = cn.face(x, z);
                    if (!Double.isNaN(f) && (Double.isNaN(face) || Double.compare(f, face) >= 0)) face = f;
                }
                if (Double.isNaN(face)) continue;
                Column c = world.cachedColumn(x, z);
                if (c.water > Column.DRY || c.toWater < 1.5f || c.volcano.crater()) continue;
                int g = ground.at(x, z);
                if (g == Detail.NONE) continue;
                int hi = (int) Math.floor(face - 0.5);
                double[] p = world.mapPoint(x, z);
                String[] rw = Boulders.rock(world, c, p[0], p[1], false);
                String rock = rw[0], weathered = rw[1];
                // (no more than CONE1 over the ground: a cone over a dip is no tower)
                int top = Math.min(hi, g + (int) CONE1);
                for (int y = g + 1; y <= top; y++) {
                    if (!open.at(x, y, z)) continue;
                    // (the stuff in streaks and patches down the face, not block by block: Java's own, RC1)
                    double n = Ops.perlin(seed ^ 0x5C4EL, x / 3.5 + y * 0.31, z / 3.5 - y * 0.27);
                    long v = (long) Ops.clamp(Math.floor((n * 0.9 + 0.5) * 20.0), 0.0, 19.0);
                    // (the face: its top block, what is seen)
                    String b;
                    if (y == top) b = v <= 8 ? "minecraft:gravel" : v <= 12 ? "minecraft:andesite" : v <= 15 ? weathered
                            : v <= 17 ? "minecraft:tuff" : rock;
                    else b = v < 8 ? "minecraft:gravel" : v < 13 ? weathered : rock;
                    out.add(new Placed(x, y, z, b));
                }
                // the ground's top under the cone's thin edge: gravel too (only where the face meets it)
                if (hi <= g && g - hi <= 1) out.add(new Placed(x, g, z, "minecraft:gravel"));
            }
        // the rolled blocks: a few past each cone's toe, down its fall line
        for (Cone cone : cones)
            for (long k = 0; k < 3; k++) {
                long s = Ops.mix(cone.seed, k);
                double reach = cone.r * (1.05 + 0.35 * (double) ((s >>> 10) % 100) / 100.0);
                double a = ((double) ((s >>> 20) % 100) / 100.0 - 0.5) * 1.2;
                double dx = cone.dirX * RustTrig.cos(a) - cone.dirZ * RustTrig.sin(a), dz = cone.dirX * RustTrig.sin(a) + cone.dirZ * RustTrig.cos(a);
                int x = (int) Math.floor(cone.x + dx * reach), z = (int) Math.floor(cone.z + dz * reach);
                if (x < x0 || x >= x0 + 16 || z < z0 || z >= z0 + 16) continue;
                Column c = world.cachedColumn(x, z);
                if (c.water > Column.DRY || c.toWater < 2.0f) continue;
                int g = ground.at(x, z);
                if (g == Detail.NONE) continue;
                double[] p = world.mapPoint(x, z);
                String rock = Boulders.rock(world, c, p[0], p[1], false)[0];
                if (open.at(x, g + 1, z)) out.add(new Placed(x, g + 1, z, rock));
            }
    }

    /** For the scan: the cones whose middle lies in the square x0..x1 z0..z1: {x, z, height, radius, fall x, fall z}. */
    public static List<double[]> conesIn(World world, int x0, int z0, int x1, int z1) {
        List<double[]> out = new ArrayList<>();
        for (int j = Math.floorDiv(z0, CELL); j <= Math.floorDiv(z1, CELL); j++)
            for (int i = Math.floorDiv(x0, CELL); i <= Math.floorDiv(x1, CELL); i++) {
                Cone c = cone(world, i, j);
                if (c != null && c.x >= x0 && c.x < x1 && c.z >= z0 && c.z < z1) out.add(new double[] {c.x, c.z, c.h, c.r, c.dirX, c.dirZ});
            }
        return out;
    }
}
