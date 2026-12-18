package horizons.ranges.map.caves.upper;

import static horizons.ranges.map.caves.upper.Upper.hash;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
import horizons.ranges.map.Surface;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.Caves.Look;
import java.util.List;

/**
 * Port of continents/caves/upper/ice.rs: ice caves (docs/caves-upper.md 3.3), at decoration (the glaciers' ice is laid
 * at the local step, glaciers.rs, before this).
 * <ul>
 *   <li><b>Glacier caves</b>: along a valley glacier's middle line, a meltwater tunnel at its bed, up to 4 high, a
 *       gravel floor, the ice its roof and walls with blue ice banded in the roof, out to the snout: the portal.
 *   <li><b>The cold country's caves</b>: within ICED blocks of the ground over the snow line, the stone about a cave's
 *       air iced over (packed ice, blue ice deeper in), and cave water under air frozen at its top.
 * </ul>
 */
public final class Ice {
    private Ice() {}

    /** How far down the cold country's caves are iced (blocks under the map's ground). */
    private static final int ICED = 24;
    /** The glacier tunnel's greatest height, and the least ice over its roof. */
    private static final double TUNNEL = 4.0;
    private static final double ROOF = 1.5;
    /** How far across the flow the middle line is looked for. */
    private static final double ACROSS = 5.0;

    private static double side(World world, int x, int z, double ax, double az, double k) {
        return Caves.inputs().ice(world, x + (int) (-az * k * ACROSS), z + (int) (ax * k * ACROSS))[0];
    }

    /**
     * The glacier tunnel's height at column x z (blocks over its bed, the ground's top), if it runs there (else NaN):
     * along a valley glacier's middle line, where its ice is thickest across the flow.
     */
    public static double tunnel(World world, int x, int z) {
        double[] ice = Caves.inputs().ice(world, x, z);
        double t = ice[0];
        boolean valley = ice[1] != 0.0;
        if (!valley || t < 2.0) return Double.NaN;
        Column c = Caves.column(world, x, z);
        double ax = (float) Math.cos(c.aspect), az = (float) Math.sin(c.aspect);
        // (the ridge of the ice across the flow: no thinner than either side ACROSS off, and a block thicker than the
        // thinner side twice as far: broad even ice has no middle line, and no tunnel)
        boolean ridge = t >= Math.max(side(world, x, z, ax, az, 1.0), side(world, x, z, ax, az, -1.0))
                && t >= Math.min(side(world, x, z, ax, az, 2.0), side(world, x, z, ax, az, -2.0)) + 1.0;
        return ridge ? Ops.clamp(t - ROOF, 2.0, TUNNEL) : Double.NaN;
    }

    /**
     * The cold country's ice over a cave's rock at p, {@code depth} under the ground: broad masses of it (low, smooth
     * noise), layered in bands by height (blue ice deeper), and the rock showing between them; null for none.
     */
    public static String sheath(long seed, int x, int y, int z, int depth) {
        double fx = x, fy = y, fz = z;
        // the masses: where they lie (in 3D, leaning with height), thicker deeper down
        double mass = Ops.perlin(seed ^ 0x1CE3L, fx / 13.0 + fy / 29.0, fz / 13.0 - fy / 23.0)
                + 0.5 * Ops.perlin(seed ^ 0x1CE4L, fx / 5.0 + fy / 11.0, fz / 5.0);
        if (mass < 0.25 - 0.012 * (double) depth) return null;
        // the bands: level layers, warped a little across the rock
        double band = Math.sin(fy / 2.3 + 2.2 * Ops.perlin(seed ^ 0x1CE5L, fx / 21.0, fz / 21.0));
        // (packed ice and blue ice only: plain ice melts by the light of a torch)
        return band > 0.55 && depth > 8 ? "minecraft:blue_ice" : "minecraft:packed_ice";
    }

    private static final int[][] CORNERS = {{0, 0}, {15, 0}, {0, 15}, {15, 15}, {8, 8}};
    private static final int[][] SIX = {{1, 0, 0}, {-1, 0, 0}, {0, 1, 0}, {0, -1, 0}, {0, 0, 1}, {0, 0, -1}};

    public static void decorate(World world, int x0, int z0, Look look, List<Placed> plan) {
        long seed = world.seed();
        // (only where the country is high and cold about the chunk)
        boolean cold = false;
        for (int[] d : CORNERS) {
            Column c = Caves.column(world, x0 + d[0], z0 + d[1]);
            if ((double) c.ground > Surface.snowLine((double) c.temperature) - 12.0) {
                cold = true;
                break;
            }
        }
        if (!cold) return;
        // each column's open air from the sky down: the lowest y of its unbroken run of air under the map's ground + 24
        // (a cave's air near a column open to the sky is the open air by a cliff, not a cave: it is not iced)
        int[][] sky = new int[16][16];
        for (int dz = 0; dz < 16; dz++) {
            for (int dx = 0; dx < 16; dx++) {
                int x = x0 + dx, z = z0 + dz;
                int top = (int) Caves.column(world, x, z).ground + 24;
                int y = top;
                while (y > (int) Upper.FLOOR_MIN && look.at(x, y - 1, z) == Cell.AIR) y--;
                sky[dz][dx] = y;
            }
        }
        for (int dz = 0; dz < 16; dz++) {
            for (int dx = 0; dx < 16; dx++) {
                int x = x0 + dx, z = z0 + dz;
                Column c = Caves.column(world, x, z);
                double ground = c.ground;
                // the glacier tunnel
                double h = tunnel(world, x, z);
                if (!Double.isNaN(h)) {
                    // the bed: the top of the ground under the ice
                    int g = (int) ground + 2;
                    while (g > (int) ground - 6) {
                        Cell k = look.at(x, g, z);
                        if (k == Cell.SOLID || k == Cell.ORE) break;
                        g--;
                    }
                    int top = g + (int) Ops.round(h);
                    for (int y = g + 1; y <= top; y++) {
                        if (look.at(x, y, z) == Cell.ICE) plan.add(new Placed(x, y, z, "minecraft:air"));
                    }
                    if (look.at(x, g, z) == Cell.SOLID) plan.add(new Placed(x, g, z, "minecraft:gravel"));
                    if (look.at(x, top + 1, z) == Cell.ICE && hash(seed ^ 0x1CE1L, x, top + 1, z) < 0.35) {
                        plan.add(new Placed(x, top + 1, z, "minecraft:blue_ice"));
                    }
                }
                // the cold country's caves, iced
                if (ground <= Surface.snowLine((double) c.temperature) - 12.0) continue;
                int g = (int) ground;
                // (air with a roof: a cave's, not the open air by a cliff, whose face the map's ground may stand behind)
                boolean roofed = false;
                int lowest = Math.max(g - ICED, (int) Upper.FLOOR_MIN);
                for (int y = g + 15; y >= lowest; y--) {
                    Cell cell = look.at(x, y, z);
                    if (cell != Cell.AIR) roofed = true;
                    if (y >= g - 2) continue;
                    if (cell == Cell.AIR) {
                        if (roofed && !bySky(sky, dx, dz, y)) {
                            for (int[] o : SIX) {
                                int px = x + o[0], py = y + o[1], pz = z + o[2];
                                if (px >> 4 != x0 >> 4 || pz >> 4 != z0 >> 4 || look.at(px, py, pz) != Cell.SOLID) continue;
                                String b = sheath(seed, px, py, pz, g - py);
                                if (b != null) plan.add(new Placed(px, py, pz, b));
                            }
                        }
                    } else if (cell == Cell.WATER && look.at(x, y + 1, z) == Cell.AIR) {
                        // (a pool's skin frozen as packed ice, which doesn't melt)
                        plan.add(new Placed(x, y, z, "minecraft:packed_ice"));
                    }
                }
            }
        }
    }

    private static boolean bySky(int[][] sky, int dx, int dz, int y) {
        for (int i = -4; i <= 4; i++) {
            for (int k = -4; k <= 4; k++) {
                int a = dx + i, b = dz + k;
                if (a >= 0 && a < 16 && b >= 0 && b < 16 && sky[b][a] <= y + 2) return true;
            }
        }
        return false;
    }
}
