package horizons.ranges.map.caves.upper;

import static horizons.ranges.map.caves.upper.Upper.AIR;
import static horizons.ranges.map.caves.upper.Upper.FLOOR_MIN;
import static horizons.ranges.map.caves.upper.Upper.LAVA;
import static horizons.ranges.map.caves.upper.Upper.OVERCUT;
import static horizons.ranges.map.caves.upper.Upper.add;
import static horizons.ranges.map.caves.upper.Upper.unit;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Peaks;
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
import java.util.concurrent.ConcurrentHashMap;

/**
 * Port of continents/caves/upper/tubes.rs: lava tubes (docs/caves-upper.md 3.2). From each volcano, two to four tubes
 * down its flanks, following the fall of the ground with a gentle meander, out past its foot. A tube keeps its roof
 * ROOF blocks under the ground; its floor is flat, its walls lined with basalt and blackstone, magma blocks in its
 * floor. A small lava pool sunk in the floor at its upper end, and one to three skylights where its roof fell in, a
 * rubble cone under each.
 */
public final class Tubes {
    private Tubes() {}

    /** The tubes' paths: step (blocks). */
    private static final double STEP = 3.0;
    /** The roof's depth under the ground (blocks): from, to. */
    private static final double ROOF0 = 6.0, ROOF1 = 9.0;
    /** A skylight's drop onto its rubble cone (blocks), at the least. */
    private static final double DROP = 5.0;
    /** The room over a rubble cone's top, under the tube's roof (blocks). */
    private static final double HEADROOM = 2.5;

    /** A tube: points along the axis (x, z, the axis' y), half-width a and half-height b, skylights, its box. */
    public static final class Tube {
        /** Points along the axis: {x, z, y}. */
        public final double[][] pts;
        public final double a, b;
        /** Skylights: the index of the point each is over, and its radius. */
        public final int[] skyAt;
        public final double[] skyR;
        public final double minX, minZ, maxX, maxZ;

        Tube(double[][] pts, double a, double b, int[] skyAt, double[] skyR, double minX, double minZ, double maxX, double maxZ) {
            this.pts = pts;
            this.a = a;
            this.b = b;
            this.skyAt = skyAt;
            this.skyR = skyR;
            this.minX = minX;
            this.minZ = minZ;
            this.maxX = maxX;
            this.maxZ = maxZ;
        }
    }

    private record Key(long seed, long x, long z) {}

    private static final ConcurrentHashMap<Key, List<Tube>> TUBES = new ConcurrentHashMap<>();

    /** Forgets the tubes made (a check that swaps the inputs between runs). */
    public static void forget() {
        TUBES.clear();
    }

    private record Volcano(double wx, double wz, Peaks.Peak p) {}

    /** The volcanoes (world middle x z, cone) whose tubes could reach x z. */
    private static List<Volcano> volcanoes(World world, int x, int z) {
        double[] m = world.mapPoint(x, z);
        // (its own cell's only: a volcano's tubes end at its cell's edge, and choosing far cells' sites builds far tiles)
        List<Volcano> out = new ArrayList<>();
        for (Peaks.Peak p : Caves.inputs().volcanoesInCell(world, m[0], m[1])) {
            double[] w = world.unwarp(p.x(), p.z());
            if (Ops.hypot(w[0] - (double) x, w[1] - (double) z) <= 1.7 * p.reach() + 40.0) out.add(new Volcano(w[0], w[1], p));
        }
        return out;
    }

    /** A volcano's tubes, made once. */
    private static List<Tube> tubesOf(World world, double wx, double wz, Peaks.Peak p) {
        Key key = new Key(world.seed(), (long) Ops.round(wx), (long) Ops.round(wz));
        List<Tube> t = TUBES.get(key);
        if (t != null) return t;
        List<Tube> made = make(world, wx, wz, p);
        TUBES.put(key, made);
        return made;
    }

    private static List<Tube> make(World world, double wx, double wz, Peaks.Peak p) {
        long s = world.seed();
        long ki = (long) Ops.round(wx), kj = (long) Ops.round(wz);
        int n = 2 + (int) (unit(s, ki, kj, 31) * 3.0);
        double turn = unit(s, ki, kj, 32) * (2.0 * Math.PI);
        double radius = p.reach();
        List<Tube> out = new ArrayList<>();
        for (int k = 0; k < n; k++) {
            long salt = 40 + 10L * k;
            double angle = turn + (2.0 * Math.PI) * ((double) k + 0.3 * unit(s, ki, kj, salt)) / (double) n;
            double dx = Math.cos(angle), dz = Math.sin(angle);
            // from outside the crater down past the foot: inland from 0.45 of the cone's reach; on an island, just past
            // the crater
            boolean island = p.kind() == Peaks.Kind.ISLAND;
            double r0 = island ? p.crater() * 1.5 + 8.0 : Math.max(0.45 * radius, p.crater() * 1.8 + 8.0);
            double length = (1.2 + 0.4 * unit(s, ki, kj, salt + 1)) * radius;
            double x = wx + dx * r0, z = wz + dz * r0;
            // (an island's cone is steeper than the tube may fall: it starts deeper, and falls faster)
            double roof0 = island ? ROOF1 : ROOF0, fall = island ? 4.0 : 3.0;
            double roof = roof0 + (ROOF1 - ROOF0) * unit(s, ki, kj, salt + 2);
            double a = 2.5 + 2.0 * unit(s, ki, kj, salt + 3);
            double b = 2.0 + 1.0 * unit(s, ki, kj, salt + 4);
            List<double[]> pts = new ArrayList<>();
            double travelled = 0.0;
            while (travelled < length - r0) {
                int ix = (int) Math.floor(x), iz = (int) Math.floor(z);
                // (out of the volcano's own cell, the tube ends: chunks there never look for it)
                double[] m = world.mapPoint(ix, iz);
                boolean own = false;
                for (Peaks.Peak q : Caves.inputs().volcanoesInCell(world, m[0], m[1])) own |= q.x() == p.x() && q.z() == p.z();
                if (!own) break;
                Column c = Caves.column(world, ix, iz);
                // (an island's tube runs on to just short of its shore, inland ones stop short of the sea)
                double sea = island ? 6.0 : 14.0, lowest = island ? 64.0 : 66.0;
                if ((double) c.toSea < sea || c.water > Column.DRY || c.toWater < 6.0f || (double) c.ground < lowest) break;
                // under a crater (another's, or its own if the path bends back), no tube
                if (c.peak == 2 && c.volcano.t() < 0.2f) break;
                // (the lowest ground over the tube's width, a flank falls across it too)
                double w = a * 1.15 + 1.0;
                double[][] offs = {{w, 0.0}, {-w, 0.0}, {0.0, w}, {0.0, -w}, {0.7 * w, 0.7 * w}, {-0.7 * w, 0.7 * w}, {0.7 * w, -0.7 * w}, {-0.7 * w, -0.7 * w}};
                float low = c.ground;
                for (double[] o : offs) {
                    low = Math.min(low, Caves.column(world, (int) Math.floor(x + o[0]), (int) Math.floor(z + o[1])).ground);
                }
                double ground = Math.floor((double) low);
                double axis = ground - roof - b;
                double y;
                if (pts.isEmpty()) {
                    y = axis;
                } else {
                    // never rising along the tube, and falling at most `fall` blocks a step (a lava fall)
                    double l2 = pts.get(pts.size() - 1)[2];
                    y = Math.max(Math.min(axis, l2), l2 - fall);
                }
                // (where the flank falls faster than that, the roof would thin: the tube ends there)
                if (y + b > ground - ROOF0) break;
                if (y - 0.55 * b < FLOOR_MIN) break;
                pts.add(new double[] {x, z, y});
                // on down the fall of the ground, held toward the way out, with a meander
                double fx = (float) Math.cos(c.aspect), fz = (float) Math.sin(c.aspect);
                double ox = (x - wx) / Ops.hypot(x - wx, z - wz), oz = (z - wz) / Ops.hypot(x - wx, z - wz);
                double wander = 0.35 * Ops.perlin(s ^ (0x7B0EL + k), travelled / 40.0, (double) ki);
                double nx = 0.5 * ox + 0.35 * fx + 0.6 * dx, nz = 0.5 * oz + 0.35 * fz + 0.6 * dz;
                double px = -nz, pz = nx;
                nx += wander * px;
                nz += wander * pz;
                double l = Math.max(Ops.hypot(nx, nz), 1e-6);
                dx = nx / l;
                dz = nz / l;
                x += dx * STEP;
                z += dz * STEP;
                travelled += STEP;
            }
            if (pts.size() < (island ? 6 : 8)) continue;
            // skylights: one to three, on the middle of the run, where the roof is thinnest
            int count = 1 + (int) (unit(s, ki, kj, salt + 5) * 3.0);
            int from = pts.size() * 3 / 10, to = pts.size() * 85 / 100;
            int[] skyAt = new int[count];
            double[] skyR = new double[count];
            for (int m = 0; m < count; m++) {
                int i = from + (int) ((double) (to - from) * ((double) m + 0.2 + 0.6 * unit(s, ki, kj, salt + 6 + m)) / (double) count);
                skyAt[m] = Math.min(i, pts.size() - 1);
                skyR[m] = 1.8 + 0.8 * unit(s, ki, kj, salt + 9 + m);
            }
            double pad = a + 4.0;
            double minX = Double.MAX_VALUE, minZ = Double.MAX_VALUE, maxX = -Double.MAX_VALUE, maxZ = -Double.MAX_VALUE;
            for (double[] q : pts) {
                minX = Math.min(minX, q[0]);
                minZ = Math.min(minZ, q[1]);
                maxX = Math.max(maxX, q[0]);
                maxZ = Math.max(maxZ, q[1]);
            }
            out.add(new Tube(pts.toArray(new double[0][]), a, b, skyAt, skyR, minX - pad, minZ - pad, maxX + pad, maxZ + pad));
        }
        return out;
    }

    public static final class Near {
        public final List<Tube> tubes;

        Near(List<Tube> tubes) {
            this.tubes = tubes;
        }
    }

    /** The tubes that reach into the chunk at x0 z0. */
    public static Near near(World world, int x0, int z0) {
        List<Tube> tubes = new ArrayList<>();
        for (Volcano v : volcanoes(world, x0 + 8, z0 + 8)) {
            for (Tube t : tubesOf(world, v.wx(), v.wz(), v.p())) {
                if (t.maxX >= (double) x0 && t.minX <= (double) (x0 + 16) && t.maxZ >= (double) z0 && t.minZ <= (double) (z0 + 16)) tubes.add(t);
            }
        }
        return new Near(tubes);
    }

    /** The nearest point of a tube's axis to x z: {horizontal distance, the axis' y there, the index along it}. */
    private static double[] nearest(Tube t, double x, double z) {
        double bd = Double.MAX_VALUE, by = 0.0, bi = 0.0;
        double[][] p = t.pts;
        for (int i = 0; i + 1 < p.length; i++) {
            double ax = p[i][0], az = p[i][1], bx = p[i + 1][0], bz = p[i + 1][1];
            double vx = bx - ax, vz = bz - az;
            double len2 = Math.max(vx * vx + vz * vz, 1e-9);
            double u = Ops.clamp(((x - ax) * vx + (z - az) * vz) / len2, 0.0, 1.0);
            double d = Ops.hypot(x - ax - u * vx, z - az - u * vz);
            if (d < bd) {
                bd = d;
                by = p[i][2] + u * (p[i + 1][2] - p[i][2]);
                bi = (double) i + u;
            }
        }
        return new double[] {bd, by, bi};
    }

    /**
     * How far column x z lies outside the nearest tube's wall (blocks past its half-width), and that tube's axis height
     * and half-height there: {out, yc, b}, or null. For the palette's fade into vanilla's caves (Blend).
     */
    public static double[] beyond(Near near, int x, int z) {
        double fx = (double) x + 0.5, fz = (double) z + 0.5;
        double[] best = null;
        for (Tube t : near.tubes) {
            if (!(fx >= t.minX - 16.0 && fx <= t.maxX + 16.0 && fz >= t.minZ - 16.0 && fz <= t.maxZ + 16.0)) continue;
            double[] q = nearest(t, fx, fz);
            double out = q[0] - t.a;
            if (best == null || Double.compare(out, best[0]) < 0) best = new double[] {out, q[1], t.b};
        }
        return best;
    }

    /** The tubes' spans in column x z. */
    public static void column(World world, Near near, int x, int z, Column c, List<Span> out) {
        double fx = (double) x + 0.5, fz = (double) z + 0.5;
        double ground = c.ground;
        for (Tube t : near.tubes) {
            if (fx < t.minX || fx > t.maxX || fz < t.minZ || fz > t.maxZ) continue;
            double[] q = nearest(t, fx, fz);
            double h = q[0], yc = q[1], along = q[2];
            // the section: a flattened ellipse, its floor flat
            double a = t.a * (1.0 + 0.12 * Ops.perlin(world.seed() ^ 0x7B10L, along / 5.0, 0.5));
            if (h < a + 1.2) {
                double ha = h / a;
                double k = Math.max(1.0 - ha * ha, 0.0);
                double chord = t.b * Math.sqrt(k);
                double floor = yc - Math.min(chord, 0.55 * t.b);
                double roof = yc + chord;
                boolean pool = along < 2.0 && h < a - 1.2;
                if (h < a) {
                    add(out, floor - (pool ? 1.0 : 0.0), roof, Mode.CUT, AIR, Kind.TUBE);
                    if (pool) {
                        add(out, floor - 1.0, floor, Mode.FILL, LAVA, Kind.TUBE);
                        add(out, floor - 2.0, floor - 1.0, Mode.LINE, Mat.TUBE_FLOOR, Kind.TUBE);
                    } else {
                        add(out, floor - 1.0, floor, Mode.LINE, Mat.TUBE_FLOOR, Kind.TUBE);
                    }
                }
                // the lining: the whole height of the section and a block about it
                add(out, yc - 0.55 * t.b - 1.0, yc + t.b + 1.0, Mode.LINE, Mat.TUBE_WALL, Kind.TUBE);
            }
            // the skylights: the roof fallen in to the sky, a rubble cone under
            for (int m = 0; m < t.skyAt.length; m++) {
                double[] p = t.pts[t.skyAt[m]];
                double r = t.skyR[m];
                double d = Ops.hypot(fx - p[0], fz - p[1]);
                double rr = r * (1.0 + 0.25 * Ops.perlin(world.seed() ^ 0x7B11L, fx / 2.5, fz / 2.5));
                double floor = p[2] - 0.55 * t.b;
                if (d < rr) add(out, p[2], ground + OVERCUT, Mode.CUT, AIR, Kind.TUBE);
                // (its top under the tube's roof, with room to walk off it along the tube: the skylight a way in)
                double cone = (Math.min(ground - DROP, p[2] + t.b - HEADROOM) - floor) - 1.3 * d;
                if (cone > 0.0 && h < t.a) add(out, floor, floor + cone, Mode.FILL, Mat.TUBE_RUBBLE, Kind.TUBE);
            }
        }
    }

    public static void sitesNear(World world, int x, int z, int r, List<Site> out) {
        for (Volcano v : volcanoes(world, x, z)) {
            for (Tube t : tubesOf(world, v.wx(), v.wz(), v.p())) {
                if (t.maxX >= (double) (x - r) && t.minX <= (double) (x + r) && t.maxZ >= (double) (z - r) && t.minZ <= (double) (z + r)) {
                    double lo = Double.MAX_VALUE, hi = -Double.MAX_VALUE;
                    for (double[] p : t.pts) {
                        lo = Math.min(lo, p[2]);
                        hi = Math.max(hi, p[2]);
                    }
                    lo -= t.b;
                    hi += t.b + 1.0;
                    out.add(new Site(Kind.TUBE, (int) t.minX, (int) lo, (int) t.minZ, (int) t.maxX, (int) hi, (int) t.maxZ));
                }
            }
        }
    }

    public static void sense(World world, int x, int z, int r, Sense sense) {
        for (Volcano v : volcanoes(world, x, z)) {
            for (Tube t : tubesOf(world, v.wx(), v.wz(), v.p())) {
                for (int m = 0; m < t.skyAt.length; m++) {
                    double[] q = t.pts[t.skyAt[m]];
                    if (Ops.hypot(q[0] - (double) x, q[1] - (double) z) <= (double) r) {
                        float g = Caves.column(world, (int) q[0], (int) q[1]).ground;
                        sense.openings.add(new Caves.Opening((float) q[0], g, (float) q[1], (float) (2.0 * t.skyR[m]), 0.0f, 1.0f, 0.0f));
                    }
                }
            }
        }
    }

    /** Every tube about x z (for the preview's tour and the tests). */
    public static List<Tube> tubesNear(World world, int x, int z) {
        List<Tube> out = new ArrayList<>();
        for (Volcano v : volcanoes(world, x, z)) out.addAll(tubesOf(world, v.wx(), v.wz(), v.p()));
        return out;
    }
}
