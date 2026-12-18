package horizons.ranges.map.caves.upper;

import static horizons.ranges.map.caves.upper.Upper.AIR;
import static horizons.ranges.map.caves.upper.Upper.COVER;
import static horizons.ranges.map.caves.upper.Upper.FLOOR_MIN;
import static horizons.ranges.map.caves.upper.Upper.OVERCUT;
import static horizons.ranges.map.caves.upper.Upper.add;
import static horizons.ranges.map.caves.upper.Upper.hash;
import static horizons.ranges.map.caves.upper.Upper.unit;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.Caves.Kind;
import horizons.ranges.map.caves.Caves.Look;
import horizons.ranges.map.caves.Caves.Sense;
import horizons.ranges.map.caves.Caves.Site;
import horizons.ranges.map.caves.upper.Upper.Mat;
import horizons.ranges.map.caves.upper.Upper.Mode;
import horizons.ranges.map.caves.upper.Upper.Span;
import java.util.ArrayList;
import java.util.List;

/**
 * Port of continents/caves/upper/karst.rs: karst (docs/caves-upper.md 3.1), solution caves in the humid country's
 * limestone. Karst is a slow regional share of the wet country, away from the sea, the cold peaks and the low ground.
 * <ul>
 *   <li>Passages on LEVELS bedding planes, stepping down from the water table: a maze where a slow noise runs near
 *       zero, 4 to 6 wide, 2 to 6 high.
 *   <li>Chambers where the cells pick them, with a flat floor on a level.
 *   <li>Sinkholes: one cell in SINK_CELL at most; a funnel in the turf and a short throat onto a rubble cone.
 *   <li>At decoration, dripstone hanging from the karst's ceilings and standing on its floors, and calcite flowstone.
 * </ul>
 */
public final class Karst {
    private Karst() {}

    /** The passages' levels: how many, and how far apart (blocks). */
    private static final int LEVELS = 5;
    /** The levels start this many under the table's. */
    private static final double UNDER = 2.0;
    private static final double LEVEL_GAP = 14.0;
    /** A passage's half-width in the network noise. */
    private static final double NET = 0.055;
    /** The chambers' cells (blocks) and the share that hold one. */
    public static final int CHAMBER_CELL = 48;
    private static final double CHAMBER_SHARE = 0.4;
    /** The sinkholes' cells (blocks) and the share of suitable ones that hold one. */
    public static final int SINK_CELL = 256;
    private static final double SINK_SHARE = 0.6;

    /** How much of karst country a column is in (0 to 1; over 0.5 it is karst). */
    public static double province(World world, int x, int z, Column c) {
        double t = c.temperature, h = c.humidity;
        if (c.ground < 72.0f || c.toSea < 48.0f || (t > 0.5 && h < 0.1) || (t > 0.2 && h < -0.1) || t < -0.45) return 0.0;
        double r = Ops.fbm(world.seed() ^ 0xCA51L, (double) x, (double) z, 2400.0, 2);
        return Ops.smooth(0.0, 0.1, r) * Ops.smooth(-0.25, -0.05, h) * Ops.smooth(72.0, 84.0, (double) c.ground);
    }

    /** A chamber: middle, radii, floor. */
    public record Chamber(double x, double z, double rx, double ry, double floor) {}

    /** A sinkhole: its middle, funnel radius and depth, the ground at its middle, and its chamber under it. */
    public record Sink(double x, double z, double r, double depth, double ground, Chamber chamber) {}

    public static final class Near {
        public final List<Chamber> chambers;
        public final List<Sink> sinks;
        /** Whether any karst lies about the chunk at all. */
        public final boolean any;

        Near(List<Chamber> chambers, List<Sink> sinks, boolean any) {
            this.chambers = chambers;
            this.sinks = sinks;
            this.any = any;
        }
    }

    /** The level of passage n at column x z (its floor's y); base NaN where there is no table about it. */
    private static double level(World world, int x, int z, int n, double base, double ground) {
        double b = Double.isNaN(base) ? ground - 70.0 : base;
        double wobble = 3.0 * Ops.fbm(world.seed() ^ (0xCA70L + n), (double) x, (double) z, 220.0, 2);
        return b - 1.0 + LEVEL_GAP * ((double) n - UNDER) + wobble;
    }

    private static final int[][] LOW = {{0, 0}, {8, 0}, {-8, 0}, {0, 8}, {0, -8}};

    public static Chamber chamberIn(World world, int i, int j) {
        long s = world.seed();
        if (unit(s, i, j, 1) > CHAMBER_SHARE) return null;
        double x = (double) (i * CHAMBER_CELL) + 10.0 + unit(s, i, j, 2) * (double) (CHAMBER_CELL - 20);
        double z = (double) (j * CHAMBER_CELL) + 10.0 + unit(s, i, j, 3) * (double) (CHAMBER_CELL - 20);
        int bx = (int) x, bz = (int) z;
        Column c = Caves.column(world, bx, bz);
        if (province(world, bx, bz, c) < 0.5) return null;
        double u = unit(s, i, j, 4);
        double rx = 6.0 + 4.0 * u, ry = 3.5 + 3.0 * u;
        double base = Table.smoothLevel(world, bx, bz);
        double ground = c.ground;
        // on the highest level whose roof keeps COVER under the ground (and the lowest ground about it)
        double low = ground;
        for (int[] d : LOW) low = Math.min(low, (double) Caves.column(world, bx + d[0], bz + d[1]).ground);
        int pick = (int) (unit(s, i, j, 5) * (double) LEVELS);
        for (int n = pick; n >= 0; n--) {
            double floor = level(world, bx, bz, n, base, ground);
            if (floor >= FLOOR_MIN && floor + 1.6 * ry <= low - COVER) return new Chamber(x, z, rx, ry, floor);
        }
        return null;
    }

    private static final int[][] FUNNEL = {{0, 0}, {6, 0}, {-6, 0}, {0, 6}, {0, -6}, {10, 10}, {-10, -10}, {10, -10}, {-10, 10}};

    public static Sink sinkIn(World world, int i, int j) {
        long s = world.seed();
        if (unit(s, i, j, 11) > SINK_SHARE) return null;
        double x = (double) (i * SINK_CELL) + 40.0 + unit(s, i, j, 12) * (double) (SINK_CELL - 80);
        double z = (double) (j * SINK_CELL) + 40.0 + unit(s, i, j, 13) * (double) (SINK_CELL - 80);
        int bx = (int) x, bz = (int) z;
        Column c = Caves.column(world, bx, bz);
        if (province(world, bx, bz, c) < 0.6 || c.toWater < 16.0f || c.water > Column.DRY) return null;
        double u = unit(s, i, j, 14);
        double r = 5.0 + 2.0 * u, depth = 3.0 + 2.0 * unit(s, i, j, 15);
        // gentle ground all over the funnel
        for (int[] d : FUNNEL) {
            Column n = Caves.column(world, bx + d[0], bz + d[1]);
            if (n.slope > 0.3f || n.toWater < 10.0f || Math.abs((double) n.ground - (double) c.ground) > 4.0) return null;
        }
        double ground = c.ground;
        // the chamber under it: the throat's foot 10 blocks over a 5-high rubble cone on its floor
        double floor = ground - depth - 15.0;
        if (floor < FLOOR_MIN) return null;
        Chamber chamber = new Chamber(x, z, 7.0 + 2.0 * u, 5.0, floor);
        return new Sink(x, z, r, depth, ground, chamber);
    }

    private static final int[][] ANY = {{0, 0}, {15, 0}, {0, 15}, {15, 15}, {8, 8}, {-24, 8}, {40, 8}, {8, -24}, {8, 40}};

    /** The chambers and sinkholes that reach into the chunk at x0 z0. */
    public static Near near(World world, int x0, int z0) {
        boolean any = false;
        for (int[] d : ANY) {
            if (province(world, x0 + d[0], z0 + d[1], Caves.column(world, x0 + d[0], z0 + d[1])) > 0.3) {
                any = true;
                break;
            }
        }
        List<Chamber> chambers = new ArrayList<>();
        List<Sink> sinks = new ArrayList<>();
        if (any) {
            int reach = 16;
            int i0 = Math.floorDiv(x0 - reach, CHAMBER_CELL), i1 = Math.floorDiv(x0 + 16 + reach, CHAMBER_CELL);
            int j0 = Math.floorDiv(z0 - reach, CHAMBER_CELL), j1 = Math.floorDiv(z0 + 16 + reach, CHAMBER_CELL);
            for (int j = j0; j <= j1; j++) {
                for (int i = i0; i <= i1; i++) {
                    Chamber ch = chamberIn(world, i, j);
                    if (ch != null) chambers.add(ch);
                }
            }
            i0 = Math.floorDiv(x0 - reach, SINK_CELL);
            i1 = Math.floorDiv(x0 + 16 + reach, SINK_CELL);
            j0 = Math.floorDiv(z0 - reach, SINK_CELL);
            j1 = Math.floorDiv(z0 + 16 + reach, SINK_CELL);
            for (int j = j0; j <= j1; j++) {
                for (int i = i0; i <= i1; i++) {
                    Sink s = sinkIn(world, i, j);
                    if (s != null) {
                        chambers.add(s.chamber());
                        sinks.add(s);
                    }
                }
            }
        }
        return new Near(chambers, sinks, any);
    }

    /** A chamber's span in column x z: {lo, hi}, or null. */
    private static double[] chamberSpan(World world, Chamber ch, int x, int z) {
        double dx = (double) x + 0.5 - ch.x(), dz = (double) z + 0.5 - ch.z();
        double wobble = 1.0 + 0.18 * Ops.perlin(world.seed() ^ 0xCA75L, (double) x / 7.0, (double) z / 7.0);
        double d = Ops.hypot(dx, dz) / (ch.rx() * wobble);
        if (d >= 1.0) return null;
        double roof = ch.floor() + 1.6 * ch.ry() * Math.sqrt(1.0 - d * d);
        return roof > ch.floor() + 1.0 ? new double[] {ch.floor(), roof} : null;
    }

    /** The karst's spans in column x z. */
    public static void column(World world, Near near, int x, int z, Column c, List<Span> out) {
        if (!near.any) return;
        double ground = c.ground;
        double p = province(world, x, z, c);
        long seed = world.seed();
        double fx = x, fz = z;
        // the passages
        if (p > 0.5) {
            double base = Table.smoothLevel(world, x, z);
            for (int n = 0; n < LEVELS; n++) {
                long s = seed ^ (0xCA80L + n);
                double warp = 30.0 * Ops.fbm(s ^ 0x11L, fx, fz, 160.0, 1);
                double net = Math.abs(Ops.fbm(s, fx + warp, fz - warp, 70.0, 2));
                if (net >= NET || Ops.fbm(s ^ 0x22L, fx, fz, 260.0, 1) < -0.15) continue;
                double q = 1.0 - net / NET;
                double floor = level(world, x, z, n, base, ground);
                double roof = floor + 1.5 + 4.5 * Math.sqrt(q);
                if (floor < FLOOR_MIN || roof > ground - COVER) continue;
                add(out, floor, roof, Mode.CUT, AIR, Kind.KARST);
            }
        }
        // the chambers
        for (Chamber ch : near.chambers) {
            double[] sp = chamberSpan(world, ch, x, z);
            if (sp != null) add(out, sp[0], Math.min(sp[1], ground - COVER), Mode.CUT, AIR, Kind.KARST);
        }
        // the sinkholes: the funnel, the throat, the rubble cone
        for (Sink s : near.sinks) {
            double dx = fx + 0.5 - s.x(), dz = fz + 0.5 - s.z();
            double rim = s.r() * (1.0 + 0.15 * Ops.perlin(seed ^ 0xCA76L, fx / 4.0, fz / 4.0));
            double d = Ops.hypot(dx, dz);
            if (d >= rim + 1.0) continue;
            double throat = 1.8 + 0.5 * Ops.perlin(seed ^ 0xCA77L, fx / 3.0, fz / 3.0);
            Chamber ch = s.chamber();
            double roof = ch.floor() + 1.6 * ch.ry();
            if (d < throat) {
                add(out, roof - 1.0, ground + OVERCUT, Mode.CUT, AIR, Kind.KARST);
            } else if (d < rim) {
                // the funnel: its turf down to the throat's lip, the soil's own slope
                double t = d / rim;
                double sag = s.depth() * (1.0 - t * t);
                double top = Math.min(s.ground() - sag, ground);
                add(out, top, ground + OVERCUT, Mode.CUT, AIR, Kind.KARST);
                String turf = t < 0.45 ? "minecraft:coarse_dirt" : hash(seed, x, 0, z) < 0.3 ? "minecraft:moss_block" : "minecraft:grass_block";
                add(out, top - 1.0, top, Mode.LINE, Mat.of(turf), Kind.KARST);
            }
            // the rubble cone under the throat, on the chamber's floor
            double cone = 5.0 - 1.1 * d;
            if (cone > 0.0) add(out, ch.floor(), ch.floor() + cone, Mode.FILL, Mat.RUBBLE, Kind.KARST);
        }
    }

    /**
     * The karst's dripstone and flowstone in the chunk at x0 z0, on finished walls (any cave in karst country, under
     * COVER).
     */
    public static void decorate(World world, int x0, int z0, Look look, List<Placed> plan) {
        if (!near(world, x0, z0).any) return;
        long seed = world.seed();
        for (int dz = 0; dz < 16; dz++) {
            for (int dx = 0; dx < 16; dx++) {
                int x = x0 + dx, z = z0 + dz;
                Column c = Caves.column(world, x, z);
                if (province(world, x, z, c) < 0.5) continue;
                int top = (int) ((double) c.ground - COVER);
                Cell above = look.at(x, top, z);
                for (int y = top - 1; y >= (int) FLOOR_MIN; y--) {
                    Cell here = look.at(x, y, z);
                    double u = hash(seed ^ 0xD819L, x, y, z);
                    if (here == Cell.AIR && above == Cell.SOLID) {
                        // a ceiling: a stalactite, now and then two long
                        if (u < 0.07) {
                            if (u < 0.025 && look.at(x, y - 1, z) == Cell.AIR && look.at(x, y - 2, z) == Cell.AIR) {
                                plan.add(new Placed(x, y, z, "minecraft:pointed_dripstone[vertical_direction=down,thickness=frustum]"));
                                plan.add(new Placed(x, y - 1, z, "minecraft:pointed_dripstone[vertical_direction=down,thickness=tip]"));
                            } else {
                                plan.add(new Placed(x, y, z, "minecraft:pointed_dripstone[vertical_direction=down,thickness=tip]"));
                            }
                            plan.add(new Placed(x, y + 1, z, "minecraft:dripstone_block"));
                        }
                    } else if (here == Cell.SOLID && above == Cell.AIR) {
                        // a floor: flowstone in patches, a stalagmite here and there
                        if (Ops.perlin(seed ^ 0xD81AL, (double) x / 5.0, (double) z / 5.0 + (double) y) > 0.15) {
                            plan.add(new Placed(x, y, z, "minecraft:calcite"));
                        }
                        if (u > 0.96 && look.at(x, y + 2, z) == Cell.AIR) {
                            plan.add(new Placed(x, y, z, "minecraft:dripstone_block"));
                            plan.add(new Placed(x, y + 1, z, "minecraft:pointed_dripstone[vertical_direction=up,thickness=tip]"));
                        }
                    }
                    above = here;
                }
            }
        }
    }

    public static void sitesNear(World world, int x, int z, int r, List<Site> out) {
        near(world, x - r, z - r);
        // the chambers and sinkholes within r (a grid of near() calls over the square)
        List<long[]> seen = new ArrayList<>();
        for (int gz = z - r; gz <= z + r; gz += 16) {
            for (int gx = x - r; gx <= x + r; gx += 16) {
                for (Chamber ch : near(world, gx & ~15, gz & ~15).chambers) {
                    int kx = (int) ch.x(), kz = (int) ch.z();
                    boolean known = false;
                    for (long[] k : seen) known |= k[0] == kx && k[1] == kz;
                    if (!known && Ops.hypot(ch.x() - (double) x, ch.z() - (double) z) <= (double) r + ch.rx()) {
                        seen.add(new long[] {kx, kz});
                        out.add(new Site(Kind.KARST, (int) (ch.x() - ch.rx()), (int) ch.floor(), (int) (ch.z() - ch.rx()),
                                (int) (ch.x() + ch.rx()), (int) (ch.floor() + 1.6 * ch.ry()) + 1, (int) (ch.z() + ch.rx())));
                    }
                }
            }
        }
    }

    public static void sense(World world, int x, int z, int r, Sense sense) {
        int i0 = Math.floorDiv(x - r, SINK_CELL), i1 = Math.floorDiv(x + r, SINK_CELL);
        int j0 = Math.floorDiv(z - r, SINK_CELL), j1 = Math.floorDiv(z + r, SINK_CELL);
        for (int j = j0; j <= j1; j++) {
            for (int i = i0; i <= i1; i++) {
                Sink s = sinkIn(world, i, j);
                if (s != null && Ops.hypot(s.x() - (double) x, s.z() - (double) z) <= (double) r) {
                    sense.openings.add(new Caves.Opening((float) s.x(), (float) (s.ground() - s.depth()), (float) s.z(), 3.6f, 0.0f, 1.0f, 0.0f));
                }
            }
        }
        // the chambers under the table's level: lakes
        List<Site> sites = new ArrayList<>();
        sitesNear(world, x, z, r, sites);
        for (Site s : sites) {
            int cx = (s.minX() + s.maxX()) / 2, cz = (s.minZ() + s.maxZ()) / 2;
            int l = Table.lakeLevel(world, cx, cz);
            if (l != Table.NONE && l > s.minY() && l < s.maxY()) {
                sense.lakes.add(new Caves.Lake((float) cx, (float) l + 1.0f, (float) cz, (float) ((s.maxX() - s.minX()) / 2)));
            }
        }
    }
}
