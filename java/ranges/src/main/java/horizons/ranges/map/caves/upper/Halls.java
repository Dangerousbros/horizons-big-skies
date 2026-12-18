package horizons.ranges.map.caves.upper;

import static horizons.ranges.map.caves.upper.Upper.AIR;
import static horizons.ranges.map.caves.upper.Upper.COVER;
import static horizons.ranges.map.caves.upper.Upper.FLOOR_MIN;
import static horizons.ranges.map.caves.upper.Upper.add;
import static horizons.ranges.map.caves.upper.Upper.hash;
import static horizons.ranges.map.caves.upper.Upper.unit;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ops;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.Caves.Kind;
import horizons.ranges.map.caves.Caves.Site;
import horizons.ranges.map.caves.upper.Upper.Mat;
import horizons.ranges.map.caves.upper.Upper.Mode;
import horizons.ranges.map.caves.upper.Upper.Span;
import java.util.ArrayList;
import java.util.List;

/**
 * Port of continents/caves/upper/halls.rs: halls under high relief (docs/caves-upper.md 3.6). Where the land about a
 * cell rises and falls by RELIEF or more within 128 blocks, now and then a great chamber deep under it, the bigger the
 * higher the relief. Its floor is flat, strewn with fallen blocks; a passage climbs from it up toward the lower ground
 * (stopping COVER under the surface), so vanilla's caves and the hall meet more often than not.
 */
public final class Halls {
    private Halls() {}

    public static final int CELL = 128;
    /** The relief (blocks, max - min of the ground within 128) a hall needs, and where it is as big as it gets. */
    public static final double RELIEF0 = 80.0, RELIEF1 = 220.0;
    private static final double SHARE = 0.35;
    /** The roof's least depth under the lowest ground over the hall. */
    private static final double DEPTH = 30.0;

    /** A hall: middle, half-lengths along and across (turned by turn), height, floor, and the passage out. */
    public record Hall(double x, double z, double ra, double rb, double turn, double h, double floor, double outX, double outZ, double outLen) {}

    /** The relief about x z: the ground's range over a ring of 128 and its middle. */
    public static double relief(World world, int x, int z) {
        double lo = Double.MAX_VALUE;
        double hi = -Double.MAX_VALUE;
        for (int k = 0; k < 16; k++) {
            double a = (double) k * (2.0 * Math.PI) / 16.0;
            for (double r : new double[] {0.0, 64.0, 128.0}) {
                double g = Caves.column(world, x + (int) (r * Math.cos(a)), z + (int) (r * Math.sin(a))).ground;
                lo = Math.min(lo, g);
                hi = Math.max(hi, g);
            }
        }
        return hi - lo;
    }

    public static Hall hallIn(World world, int i, int j) {
        long s = world.seed();
        if (unit(s, i, j, 61) > SHARE) return null;
        double x = (double) (i * CELL) + 28.0 + unit(s, i, j, 62) * (double) (CELL - 56);
        double z = (double) (j * CELL) + 28.0 + unit(s, i, j, 63) * (double) (CELL - 56);
        int bx = (int) x, bz = (int) z;
        Column c = Caves.column(world, bx, bz);
        if (c.toSea < 64.0f || c.ground < 90.0f || c.peak == 2) return null;
        double rel = relief(world, bx, bz);
        if (rel < RELIEF0) return null;
        double size = Ops.clamp((rel - RELIEF0) / (RELIEF1 - RELIEF0), 0.0, 1.0);
        double ra = 9.0 + 11.0 * size * (0.8 + 0.4 * unit(s, i, j, 64));
        double rb = ra * (0.6 + 0.3 * unit(s, i, j, 65));
        double h = 12.0 + 18.0 * size * (0.7 + 0.3 * unit(s, i, j, 66));
        double turn = unit(s, i, j, 67) * Math.PI;
        // the lowest ground over it
        double low = c.ground;
        for (int k = 0; k < 8; k++) {
            double a = (double) k * (2.0 * Math.PI) / 8.0;
            float g = Caves.column(world, bx + (int) (ra * Math.cos(a)), bz + (int) (ra * Math.sin(a))).ground;
            low = Math.min(low, (double) g);
        }
        double floor = Math.floor(low - DEPTH - h - 10.0 * unit(s, i, j, 68));
        if (floor < FLOOR_MIN + 10.0) return null;
        // the passage out, toward the lower ground (the way the ground falls at the middle)
        double ox = (float) Math.cos(c.aspect), oz = (float) Math.sin(c.aspect);
        return new Hall(x, z, ra, rb, turn, h, floor, ox, oz, 50.0);
    }

    public static final class Near {
        public final List<Hall> halls;

        Near(List<Hall> halls) {
            this.halls = halls;
        }
    }

    public static Near near(World world, int x0, int z0) {
        int reach = 80;
        int i0 = Math.floorDiv(x0 - reach, CELL), i1 = Math.floorDiv(x0 + 16 + reach, CELL);
        int j0 = Math.floorDiv(z0 - reach, CELL), j1 = Math.floorDiv(z0 + 16 + reach, CELL);
        List<Hall> halls = new ArrayList<>();
        for (int j = j0; j <= j1; j++) {
            for (int i = i0; i <= i1; i++) {
                Hall h = hallIn(world, i, j);
                if (h != null) halls.add(h);
            }
        }
        return new Near(halls);
    }

    public static void column(World world, Near near, int x, int z, Column c, List<Span> out) {
        double fx = (double) x + 0.5, fz = (double) z + 0.5;
        long seed = world.seed();
        for (Hall h : near.halls) {
            double dx = fx - h.x(), dz = fz - h.z();
            double ct = Math.cos(h.turn()), st = Math.sin(h.turn());
            double u = dx * ct + dz * st, v = -dx * st + dz * ct;
            double wobble = 1.0 + 0.14 * Ops.perlin(seed ^ 0x4A11L, fx / 9.0, fz / 9.0);
            double ua = u / h.ra(), vb = v / h.rb();
            double d = Math.sqrt(ua * ua + vb * vb) / wobble;
            if (d < 1.0) {
                // a dome over a flat floor
                double roof = h.floor() + h.h() * Math.sqrt(1.0 - d * d);
                add(out, h.floor(), roof, Mode.CUT, AIR, Kind.HALL);
                // the breakdown: blocks fallen from the roof, in heaps a few blocks across
                int bi = (int) Math.floor(fx / 3.0), bj = (int) Math.floor(fz / 3.0);
                double k = hash(seed ^ 0x4A12L, bi, 0, bj);
                if (d < 0.85 && k < 0.22) {
                    double heap = 1.0 + Math.floor(k / 0.22 * 2.5);
                    add(out, h.floor(), h.floor() + heap, Mode.FILL, Mat.RUBBLE, Kind.HALL);
                }
            }
            // the passage out, from the middle out past the edge, climbing a block in two
            double along = dx * h.outX() + dz * h.outZ(), across = Math.abs(-dx * h.outZ() + dz * h.outX());
            double start = 0.5 * Math.min(h.ra(), h.rb());
            if (along > start && along < start + h.outLen() && across < 2.2) {
                double floor = h.floor() + 0.5 * (along - start);
                double roof = floor + 3.5 - 0.3 * across;
                if (roof < (double) c.ground - COVER) add(out, floor, roof, Mode.CUT, AIR, Kind.HALL);
            }
        }
    }

    public static void sitesNear(World world, int x, int z, int r, List<Site> out) {
        int i0 = Math.floorDiv(x - r, CELL), i1 = Math.floorDiv(x + r, CELL);
        int j0 = Math.floorDiv(z - r, CELL), j1 = Math.floorDiv(z + r, CELL);
        for (int j = j0; j <= j1; j++) {
            for (int i = i0; i <= i1; i++) {
                Hall h = hallIn(world, i, j);
                if (h != null) {
                    double m = Math.max(h.ra(), h.rb());
                    out.add(new Site(Kind.HALL, (int) (h.x() - m), (int) h.floor(), (int) (h.z() - m),
                            (int) (h.x() + m), (int) (h.floor() + h.h()) + 1, (int) (h.z() + m)));
                }
            }
        }
    }
}
