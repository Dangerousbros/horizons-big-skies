package horizons.ranges.map.caves.upper;

import static horizons.ranges.map.caves.upper.Upper.AIR;
import static horizons.ranges.map.caves.upper.Upper.STONE;
import static horizons.ranges.map.caves.upper.Upper.WATER;
import static horizons.ranges.map.caves.upper.Upper.add;
import static horizons.ranges.map.caves.upper.Upper.unit;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ops;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.Caves.Kind;
import horizons.ranges.map.caves.Caves.Sense;
import horizons.ranges.map.caves.Caves.Site;
import horizons.ranges.map.caves.upper.Upper.Mat;
import horizons.ranges.map.caves.upper.Upper.Mode;
import horizons.ranges.map.caves.upper.Upper.Span;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Port of continents/caves/upper/sea.rs: sea caves carried on inland (docs/caves-upper.md 3.4). The coast's sea caves
 * (carve.rs: the undercut at a cliffed headland's waterline) stay as they are; on about a third of them a passage
 * carries on from the cave's back for 20 to 48 blocks, 4 to 7 wide, its floor rising from under the sea to a little
 * beach of sand and gravel at its end, its roof falling from 6-9 to 3. The sea fills it to its level (and stone walls it
 * where it would meet a dry cave). It stops where the headland would hold less than ROOF blocks over it, and at any
 * stream.
 */
public final class Sea {
    private Sea() {}

    public static final int CELL = 64;
    private static final double SHARE = 0.35;
    private static final double LENGTH0 = 20.0, LENGTH1 = 48.0;
    /** The least rock over the passage's roof. */
    private static final double ROOF = 5.0;
    /** The sea's top water block. */
    private static final double SEA = 62.0;

    /** A passage: points along it ({x, z, floor y, roof y, half-width}) and its box. */
    public static final class Passage {
        public final double[][] pts;
        public final double minX, minZ, maxX, maxZ;

        Passage(double[][] pts, double minX, double minZ, double maxX, double maxZ) {
            this.pts = pts;
            this.minX = minX;
            this.minZ = minZ;
            this.maxX = maxX;
            this.maxZ = maxZ;
        }
    }

    private record Key(long seed, int i, int j) {}

    private static final ConcurrentHashMap<Key, Optional<Passage>> PASSAGES = new ConcurrentHashMap<>();

    /** Forgets the passages made (a check that swaps the inputs between runs). */
    public static void forget() {
        PASSAGES.clear();
    }

    private static boolean seaCave(Column c) {
        return c.hollowLo < c.hollowHi && c.hollowLo < 63.0f;
    }

    private static Passage passageIn(World world, int i, int j) {
        Key key = new Key(world.seed(), i, j);
        Optional<Passage> got = PASSAGES.get(key);
        if (got != null) return got.orElse(null);
        Passage made = make(world, i, j);
        if (PASSAGES.size() > 200_000) PASSAGES.clear();
        PASSAGES.put(key, Optional.ofNullable(made));
        return made;
    }

    private static double sea(World world, double x, double z, double dx, double dz) {
        return Caves.column(world, (int) (x + dx), (int) (z + dz)).toSea;
    }

    private static Passage make(World world, int i, int j) {
        long s = world.seed();
        int x0 = i * CELL, z0 = j * CELL;
        if (Caves.column(world, x0 + CELL / 2, z0 + CELL / 2).toSea > 60.0f || unit(s, i, j, 71) > SHARE) return null;
        // the cave's back: its column furthest from the sea in the cell
        boolean found = false;
        float bSea = 0;
        int bx = 0, bz = 0;
        for (int dz = 0; dz < CELL; dz += 3) {
            for (int dx = 0; dx < CELL; dx += 3) {
                Column c = Caves.column(world, x0 + dx, z0 + dz);
                if (seaCave(c) && (!found || c.toSea > bSea)) {
                    found = true;
                    bSea = c.toSea;
                    bx = x0 + dx;
                    bz = z0 + dz;
                }
            }
        }
        if (!found) return null;
        double length = LENGTH0 + (LENGTH1 - LENGTH0) * unit(s, i, j, 72);
        double width = 2.0 + 1.5 * unit(s, i, j, 73);
        double x = (double) bx + 0.5, z = (double) bz + 0.5;
        List<double[]> pts = new ArrayList<>();
        double travelled = 0.0;
        while (travelled <= length) {
            // inland: up the distance to the sea, with a little wander
            double gx = sea(world, x, z, 3.0, 0.0) - sea(world, x, z, -3.0, 0.0);
            double gz = sea(world, x, z, 0.0, 3.0) - sea(world, x, z, 0.0, -3.0);
            double l = Ops.hypot(gx, gz);
            if (l < 1e-3) break;
            double w = 0.4 * Ops.perlin(s ^ 0x5EA1L, travelled / 12.0, (double) (i * 31 + j));
            double dx = gx / l - w * gz / l, dz = gz / l + w * gx / l;
            double t = travelled / length;
            double floor = 58.0 + 5.5 * t;
            double roof = floor + 9.0 - 6.0 * t;
            Column c = Caves.column(world, (int) x, (int) z);
            if ((c.water > Column.DRY && c.water > c.bottom) || (double) c.ground - roof < ROOF) break;
            pts.add(new double[] {x, z, floor, roof, width * (1.0 - 0.3 * t)});
            double n = Ops.hypot(dx, dz);
            x += 1.5 * dx / n;
            z += 1.5 * dz / n;
            travelled += 1.5;
        }
        if (pts.size() < 8) return null;
        double pad = width + 3.0;
        double minX = Double.MAX_VALUE, minZ = Double.MAX_VALUE, maxX = -Double.MAX_VALUE, maxZ = -Double.MAX_VALUE;
        for (double[] p : pts) {
            minX = Math.min(minX, p[0]);
            minZ = Math.min(minZ, p[1]);
            maxX = Math.max(maxX, p[0]);
            maxZ = Math.max(maxZ, p[1]);
        }
        return new Passage(pts.toArray(new double[0][]), minX - pad, minZ - pad, maxX + pad, maxZ + pad);
    }

    public static final class Near {
        public final List<Passage> passages;

        Near(List<Passage> passages) {
            this.passages = passages;
        }
    }

    public static Near near(World world, int x0, int z0) {
        List<Passage> passages = new ArrayList<>();
        if (Caves.column(world, x0 + 8, z0 + 8).toSea > 120.0f) return new Near(passages);
        int reach = 56;
        int i0 = Math.floorDiv(x0 - reach, CELL), i1 = Math.floorDiv(x0 + 16 + reach, CELL);
        int j0 = Math.floorDiv(z0 - reach, CELL), j1 = Math.floorDiv(z0 + 16 + reach, CELL);
        for (int j = j0; j <= j1; j++) {
            for (int i = i0; i <= i1; i++) {
                Passage p = passageIn(world, i, j);
                if (p != null && p.maxX >= (double) x0 && p.minX <= (double) (x0 + 16) && p.maxZ >= (double) z0 && p.minZ <= (double) (z0 + 16)) {
                    passages.add(p);
                }
            }
        }
        return new Near(passages);
    }

    public static void column(World world, Near near, int x, int z, Column col, List<Span> out) {
        double fx = (double) x + 0.5, fz = (double) z + 0.5;
        for (Passage p : near.passages) {
            if (fx < p.minX || fx > p.maxX || fz < p.minZ || fz > p.maxZ) continue;
            // the nearest point along it
            double bd = Double.MAX_VALUE, bt = 0.0;
            double[] bq = new double[5];
            double[][] pts = p.pts;
            for (int k = 0; k + 1 < pts.length; k++) {
                double[] a = pts[k], b = pts[k + 1];
                double vx = b[0] - a[0], vz = b[1] - a[1];
                double u = Ops.clamp(((fx - a[0]) * vx + (fz - a[1]) * vz) / Math.max(vx * vx + vz * vz, 1e-9), 0.0, 1.0);
                double d = Ops.hypot(fx - a[0] - u * vx, fz - a[1] - u * vz);
                if (d < bd) {
                    for (int n = 0; n < 5; n++) bq[n] = a[n] + u * (b[n] - a[n]);
                    bd = d;
                    bt = ((double) k + u) / (double) (pts.length - 1);
                }
            }
            double d = bd, t = bt;
            double floor = bq[2], roof = bq[3], half = bq[4];
            if (d < half) {
                double dh = d / half;
                double k = Math.sqrt(1.0 - dh * dh);
                double top = floor + (roof - floor) * (0.4 + 0.6 * k);
                add(out, floor, top, Mode.CUT, AIR, Kind.SEA);
                // the sea in it, to its level
                add(out, floor, Math.min(top, SEA + 1.0), Mode.FILL, WATER, Kind.SEA);
                // its floor: sand and gravel at the back, a beach over the water
                String bed = t > 0.6 ? ((int) (fx + fz) % 3 == 0 ? "minecraft:gravel" : "minecraft:sand") : "minecraft:gravel";
                add(out, floor - 1.0, floor, Mode.LINE, Mat.of(bed), Kind.SEA);
                // under the sea's level, no dry cave beneath its floor
                if (floor < SEA + 1.0) add(out, floor - 3.0, floor, Mode.SEAL, STONE, Kind.SEA);
            } else if (d < half + 1.5 && floor < SEA + 1.0) {
                // walled where the sea in it would meet a dry cave
                add(out, floor - 1.0, SEA + 1.0, Mode.SEAL, STONE, Kind.SEA);
            }
        }
    }

    public static void sitesNear(World world, int x, int z, int r, List<Site> out) {
        int i0 = Math.floorDiv(x - r - 56, CELL), i1 = Math.floorDiv(x + r + 56, CELL);
        int j0 = Math.floorDiv(z - r - 56, CELL), j1 = Math.floorDiv(z + r + 56, CELL);
        for (int j = j0; j <= j1; j++) {
            for (int i = i0; i <= i1; i++) {
                Passage p = passageIn(world, i, j);
                if (p != null && p.maxX >= (double) (x - r) && p.minX <= (double) (x + r) && p.maxZ >= (double) (z - r) && p.minZ <= (double) (z + r)) {
                    out.add(new Site(Kind.SEA, (int) p.minX, 57, (int) p.minZ, (int) p.maxX, 68, (int) p.maxZ));
                }
            }
        }
    }

    /** The sea passages within r blocks of x z: their points ({x, z, floor y, roof y, half-width}), from the sea inward. */
    public static List<double[][]> passagesNear(World world, int x, int z, int r) {
        int i0 = Math.floorDiv(x - r, CELL), i1 = Math.floorDiv(x + r, CELL);
        int j0 = Math.floorDiv(z - r, CELL), j1 = Math.floorDiv(z + r, CELL);
        List<double[][]> out = new ArrayList<>();
        for (int j = j0; j <= j1; j++) {
            for (int i = i0; i <= i1; i++) {
                Passage p = passageIn(world, i, j);
                if (p != null) out.add(p.pts.clone());
            }
        }
        return out;
    }

    public static void sense(World world, int x, int z, int r, Sense sense) {
        List<Site> sites = new ArrayList<>();
        if (Caves.column(world, x, z).toSea > 200.0f) return;
        sitesNear(world, x, z, r, sites);
        for (Site s : sites) {
            float cx = (float) (s.minX() + s.maxX()) / 2.0f, cz = (float) (s.minZ() + s.maxZ()) / 2.0f;
            sense.lakes.add(new Caves.Lake(cx, (float) SEA + 1.0f, cz, (float) ((s.maxX() - s.minX()) / 2)));
        }
    }
}
