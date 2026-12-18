package horizons.ranges.map.caves.deep;

import static horizons.ranges.map.caves.deep.Deep.FLOOR;
import static horizons.ranges.map.caves.deep.Deep.TOP;
import static horizons.ranges.map.caves.deep.Deep.hash3;
import static horizons.ranges.map.caves.deep.Deep.noise3;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.Caves.Cell;
import java.util.ArrayList;
import java.util.List;

/**
 * Port of continents/caves/deep/variants.rs: the variants of vanilla's own cave biomes (docs/caves.md 2.5), only where
 * vanilla already puts them, under the band:
 *
 * <ul>
 *   <li><b>Deep dark rifts</b>: a crevasse 3 to 6 wide and 20 to 35 deep, lined with sculk, a few sculk sensors on its
 *       floor; and at one end a hall of sculk-wrapped ruins. No shrieker, no catalyst: no warden comes of them.
 *   <li><b>The sculk fringe</b> ({@code fringe}): sculk and sculk veins reaching up to 24 blocks out of the deep dark
 *       into the caves beside it, thinning out, laid as the chunk is decorated.
 * </ul>
 */
public final class Variants {
    private Variants() {}

    // ---- deep dark rifts -------------------------------------------------------------------------------------------

    public static final class Rift implements Deep.Plan {
        final long seed;
        final double[][] pts;
        final int top;
        final int bottom;
        final double half;
        final Rooms.Domes hall;

        Rift(long seed, double[][] pts, int top, int bottom, double half, Rooms.Domes hall) {
            this.seed = seed;
            this.pts = pts;
            this.top = top;
            this.bottom = bottom;
            this.half = half;
            this.hall = hall;
        }

        /** The distance from the course and the share along it. */
        private double[] near(double x, double z) {
            double bd = Double.MAX_VALUE, bs = 0.0;
            int n = pts.length - 1;
            for (int k = 0; k < n; k++) {
                double[] a = pts[k], b = pts[k + 1];
                double vx = b[0] - a[0], vz = b[1] - a[1];
                double t = Ops.clamp(((x - a[0]) * vx + (z - a[1]) * vz) / (vx * vx + vz * vz), 0.0, 1.0);
                double d = Math.hypot(x - a[0] - t * vx, z - a[1] - t * vz);
                if (d < bd) {
                    bd = d;
                    bs = ((double) k + t) / (double) n;
                }
            }
            return new double[] {bd, bs};
        }

        /** The rift's half-width at a share s along it and height y (a V, tapering at its ends). */
        private double width(double s, int y) {
            double end = Math.min(Math.min(s, 1.0 - s) * 6.0, 1.0);
            double v = (double) (y - bottom) / (double) (top - bottom);
            return half * end * (0.3 + 0.7 * Ops.clamp(v, 0.0, 1.0)) * (1.0 + 0.3 * noise3(seed, s * 40.0, y, 0.0, 6.0));
        }

        private boolean whole(int gx, int gz) {
            return hash3(seed, gx, 0, gz, 0x9111) < 0.45;
        }

        private int height(int gx, int gz, int floor, int roof) {
            return whole(gx, gz) ? roof - floor - 2 : 1 + (int) (hash3(seed, gx, 1, gz, 0x9112) * 5.0);
        }

        /** A ruin's block at a hall block: a colonnade on a 6-block grid, 2 by 2 pillars, some broken short, lintels
         * between the whole ones, a share wrapped in sculk. */
        private String ruin(int x, int y, int z, int floor, int roof) {
            int gx = Math.floorDiv(x, 6), gz = Math.floorDiv(z, 6);
            int lx = Math.floorMod(x, 6), lz = Math.floorMod(z, 6);
            int k = y - floor;
            boolean pillar = lx < 2 && lz < 2 && k >= 1 && k <= height(gx, gz, floor, roof);
            boolean lintel = whole(gx, gz) && k == roof - floor - 2 && ((lx < 2 && whole(gx, gz + 1)) || (lz < 2 && whole(gx + 1, gz)));
            if (!(pillar || lintel)) return null;
            double h = hash3(seed, x, y, z, 0x9113);
            if (h < 0.4) return "minecraft:sculk";
            if (lintel) return "minecraft:deepslate_tiles";
            if (pillar && k == height(gx, gz, floor, roof) && whole(gx, gz)) return "minecraft:chiseled_deepslate";
            if (h < 0.6) return "minecraft:cracked_deepslate_bricks";
            return "minecraft:deepslate_bricks";
        }

        @Override
        public void column(int x, int z, Deep.Puts out) {
            double fx = x + 0.5, fz = z + 0.5;
            // the ruin hall
            int[] span = hall.span(x, z);
            if (span != null) {
                int floor = span[0], roof = span[1];
                for (int y = floor - 3; y < floor; y++) out.seal(y, "minecraft:deepslate");
                out.set(floor, hash3(seed, x, floor, z, 0x5C) < 0.5 ? "minecraft:sculk" : "minecraft:deepslate_tiles");
                for (int y = floor + 1; y <= roof; y++) {
                    String r = ruin(x, y, z, floor, roof);
                    out.set(y, r != null ? r : "minecraft:air");
                }
                out.coat(roof + 1, "minecraft:sculk");
                out.damp(roof + 2, "minecraft:deepslate");
            }
            // the crevasse
            double[] ds = near(fx, fz);
            double d = ds[0], s = ds[1];
            if (d > half + 2.0) return;
            for (int y = bottom - 1; y <= top; y++) {
                double w = width(s, y);
                if (d <= w) {
                    String p;
                    if (y == bottom) p = hash3(seed, x, y, z, 0x5E) < 0.03 ? "minecraft:sculk_sensor" : "minecraft:air";
                    else if (y < bottom) p = "minecraft:sculk";
                    else p = "minecraft:air";
                    out.set(y, p);
                } else if (d <= w + 1.2) {
                    out.coat(y, "minecraft:sculk");
                    out.seal(y, "minecraft:deepslate");
                }
            }
        }

        public void decorate(Deep site, int x0, int z0, Caves.Look look, List<Placed> plan) {
            // sculk veins on the rift's lining where it meets the air
            Deep.Planned planned = new Deep.Planned(site, x0, z0, 1);
            planned.inChunk(x0, z0, (x, z, puts) -> {
                for (int i = 0; i < puts.n; i++) {
                    int y = puts.y[i];
                    if (puts.op[i] != Deep.Put.Op.SET || !puts.block[i].equals("minecraft:air") || look.at(x, y, z) != Cell.AIR
                            || hash3(seed, x, y, z, 0x7E1) > 0.18)
                        continue;
                    List<int[]> faces = new ArrayList<>();
                    for (int[] d : Deep.SIDES) if (look.at(x + d[0], y + d[1], z + d[2]) == Cell.SOLID) faces.add(d);
                    String s = veins(faces);
                    if (s != null) plan.add(new Placed(x, y, z, s));
                }
            });
        }
    }

    private static boolean has(List<int[]> sides, int x, int y, int z) {
        for (int[] d : sides) if (d[0] == x && d[1] == y && d[2] == z) return true;
        return false;
    }

    /** A sculk vein's state on the given solid sides, or null for none. */
    static String veins(List<int[]> sides) {
        if (sides.isEmpty()) return null;
        return "minecraft:sculk_vein[down=" + has(sides, 0, -1, 0) + ",east=" + has(sides, 1, 0, 0) + ",north="
                + has(sides, 0, 0, -1) + ",south=" + has(sides, 0, 0, 1) + ",up=" + has(sides, 0, 1, 0)
                + ",waterlogged=false,west=" + has(sides, -1, 0, 0) + "]";
    }

    /** Rust's {@code Option<(Rift, ([i32; 3], [i32; 3]))>}. */
    public record Planned(Rift rift, int[] min, int[] max) {}

    public static Planned rift(World world, Ops.Rng rng, double[] at, double[] cell) {
        long seed = Ops.mix(world.seed(), rng.nextU64());
        Column c = world.cachedColumn((int) at[0], (int) at[1]);
        // inside vanilla's deep dark (depth 1.1 and more under the map's ground), under the band
        int darkTop = (int) Math.floor((double) c.ground - 1.1 * 128.0) - 2;
        int top = Math.min(Math.min(darkTop, TOP - 2), -16);
        int depth = (int) Deep.rint(rng, 20, 36);
        int bottom = Math.max(top - depth, FLOOR + 1);
        if (top - bottom < 14 || Deep.vanillaUnder(c, top) != Deep.Under.DEEP_DARK) return Deep.no("floor");
        int n = (int) Deep.rint(rng, 12, 26);
        double a = rng.uniform(0.0, 2.0 * Math.PI);
        double[][] pts = new double[n][];
        pts[0] = at;
        for (int k = 1; k < n; k++) {
            double[] p = pts[k - 1];
            a += rng.normal() * 0.15;
            pts[k] = new double[] {p[0] + 4.0 * Math.cos(a), p[1] + 4.0 * Math.sin(a)};
        }
        for (double[] p : pts) {
            if (p[0] < cell[0] + 40.0 || p[0] > cell[2] - 40.0 || p[1] < cell[1] + 40.0 || p[1] > cell[3] - 40.0)
                return Deep.no("cell edge");
            Column pc = world.cachedColumn((int) p[0], (int) p[1]);
            if (Deep.vanillaUnder(pc, top) != Deep.Under.DEEP_DARK || pc.toSea < Deep.SEA_CLEAR) return Deep.no("vanilla biome");
        }
        double[] end = pts[n - 1];
        double hr = rng.uniform(12.0, 18.0);
        int hallY = bottom + (int) Deep.rint(rng, 4, 9);
        double hallH = Math.min(rng.uniform(10.0, 13.0), (double) (top + 6 - hallY));
        double[] hc = {end[0] + Math.cos(a) * hr * 0.7, end[1] + Math.sin(a) * hr * 0.7};
        double[] hrr = {hr, hr * rng.uniform(0.75, 1.0)};
        Rooms.Domes hall = new Rooms.Domes(seed ^ 0x4A11, List.of(new Rooms.Dome(hc, hrr, hallY, hallH)));
        if (!Deep.groundSuits(world, Deep.Type.DARK, at, 20.0, bottom, top)) return Deep.no("ground");
        double half = rng.uniform(1.5, 3.0);
        double x0 = Double.MAX_VALUE, z0 = Double.MAX_VALUE, x1 = -Double.MAX_VALUE, z1 = -Double.MAX_VALUE;
        for (double[] p : pts) {
            x0 = Math.min(x0, p[0]);
            z0 = Math.min(z0, p[1]);
            x1 = Math.max(x1, p[0]);
            z1 = Math.max(z1, p[1]);
        }
        int[][] hb = hall.bounds();
        int[] min = {Math.min((int) Math.floor(x0 - half - 4.0), hb[0][0]), bottom - 2, Math.min((int) Math.floor(z0 - half - 4.0), hb[0][2])};
        int[] max = {Math.max((int) Math.ceil(x1 + half + 4.0), hb[1][0]), Math.min(Math.max(top, hb[1][1]), TOP),
                Math.max((int) Math.ceil(z1 + half + 4.0), hb[1][2])};
        List<double[]> sample = new ArrayList<>();
        for (int k = 0; k < n; k += 3) sample.add(pts[k]);
        sample.add(hall.domes.get(0).c());
        if (!Deep.clearOfStructures(world, new double[] {min[0], min[2], max[0], max[2]}, sample, hr + 10.0))
            return Deep.no("structures");
        return new Planned(new Rift(seed, pts, top, bottom, half, hall), min, max);
    }

    // ---- the sculk fringe --------------------------------------------------------------------------------------------

    /** How far (blocks) the sculk reaches out of the deep dark. */
    static final double FRINGE = 24.0;

    /** The sculk fringe in the chunk at x0 z0: on the floors of vanilla's caves just above or beside the deep dark,
     * sculk veins and now and then sculk, thinning out over FRINGE blocks. */
    public static void fringe(World world, int x0, int z0, Caves.Look look, List<Placed> plan) {
        Column mid = world.cachedColumn(x0 + 8, z0 + 8);
        // only near the deep dark: low erosion and deep ground
        if (mid.erosion > -0.2f || mid.ground < 70.0f) return;
        long seed = world.seed();
        // nothing near an ancient city (its own sculk is vanilla's)
        double[] box = {x0, z0, x0 + 15, z0 + 15};
        if (!Deep.clearOfStructures(world, box, List.<double[]>of(new double[] {x0 + 8, z0 + 8}), 12.0)) return;
        String down = veins(List.<int[]>of(new int[] {0, -1, 0}));
        for (int z = z0; z < z0 + 16; z++)
            for (int x = x0; x < x0 + 16; x++) {
                Column c = world.cachedColumn(x, z);
                double darkTop = (double) c.ground - 1.1 * 128.0;
                // how far out of the deep dark sideways (an erosion margin, in blocks), and the floor's height range
                double side = c.erosion <= -0.375f ? 0.0 : ((double) c.erosion + 0.375) / 0.1 * FRINGE;
                if (side >= FRINGE) continue;
                int lo = Math.max((int) Math.floor(darkTop) - (side > 0.0 ? 8 : 0), -62);
                int hi = Math.min((int) (darkTop + FRINGE), TOP);
                for (int y = lo; y <= hi; y++) {
                    double up = Math.max((double) y - darkTop, 0.0);
                    double out = Math.max(up, side);
                    if (out >= FRINGE || (side == 0.0 && up == 0.0 && (double) y < darkTop)) continue;
                    double f = 1.0 - out / FRINGE;
                    double h = hash3(seed, x, y, z, 0xF61);
                    if (h > 0.3 * f * f) continue;
                    if (look.at(x, y, z) != Cell.AIR || look.at(x, y - 1, z) != Cell.SOLID) continue;
                    if (h < 0.06 * f * f) plan.add(new Placed(x, y - 1, z, "minecraft:sculk"));
                    else plan.add(new Placed(x, y, z, down));
                }
            }
    }
}
