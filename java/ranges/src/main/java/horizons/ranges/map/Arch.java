package horizons.ranges.map;

import static horizons.ranges.map.Ops.smooth;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;

/**
 * Port of continents/arch.rs: natural arches, where erosion makes them, at most one in each SITE-block cell of the
 * world: sea arches on cliffed coasts, desert windows through the hot country's fins, and natural bridges over a
 * stream in a walled gorge. The glue reads them as two densities: {@link #solid} and {@link #opening}. They are found
 * from the map alone (world columns), so every chunk agrees on them.
 */
public final class Arch {
    /** The cell each arch site belongs to, in blocks. */
    public static final int SITE = 384;
    static final double SEA_CHANCE = 0.45, DESERT_CHANCE = 0.8, BRIDGE_CHANCE = 0.8;
    static final double REACH = 40.0;
    static final double SEA = 63.0, SEA_BASE = 61.0;
    static final int SEARCH = 7;
    static final double FIN_SIDE = 8.0, FIN_WINDOW = 14.0;

    public enum Kind { SEA, DESERT, BRIDGE }

    public final Kind kind;
    /** Its centre (x, z: Rust's {@code centre}), and the direction its span runs (a unit vector: Rust's {@code dir}). */
    public final double centreX, centreZ, dirX, dirZ;
    /** The height its ring stands on (the springing line). */
    public final double base;
    /** The ring's radius to the middle of its rock, the rock's thickness and the arch's breadth across its span. */
    public final double radius, thick, breadth;
    /** Height over width. */
    public final double rise;
    /** The ring's squareness: 2 round, higher flatter at the crown. */
    public final double square;
    /** The ground at its two feet (+dir, -dir: Rust's {@code feet}), and how far down its rock reaches (y). */
    public final double foot0, foot1, floor;
    final long seed;

    Arch(Kind kind, double cx, double cz, double dx, double dz, double base, double radius, double thick, double breadth,
            double rise, double square, double foot0, double foot1, double floor, long seed) {
        this.kind = kind;
        this.centreX = cx;
        this.centreZ = cz;
        this.dirX = dx;
        this.dirZ = dz;
        this.base = base;
        this.radius = radius;
        this.thick = thick;
        this.breadth = breadth;
        this.rise = rise;
        this.square = square;
        this.foot0 = foot0;
        this.foot1 = foot1;
        this.floor = floor;
        this.seed = seed;
    }

    @Override
    public String toString() {
        return String.format(java.util.Locale.ROOT, "Arch{%s centre %.1f %.1f dir %.3f %.3f base %.1f r %.2f thick %.2f breadth %.2f rise %.2f square %.2f feet %.1f %.1f floor %.1f}",
                kind, centreX, centreZ, dirX, dirZ, base, radius, thick, breadth, rise, square, foot0, foot1, floor);
    }

    /** The arch of a site cell, or null. */
    public static Arch site(World world, int cx, int cz) {
        Ops.Rng r = new Ops.Rng(Ops.mix4(world.seed(), (long) cx, (long) cz, 0xA2C5L));
        double roll = r.f64();
        long seed = r.nextU64();
        if (roll >= Math.max(SEA_CHANCE, DESERT_CHANCE)) return null;
        double span = (double) SITE - 2.0 * REACH;
        int[] order = new int[SEARCH * SEARCH];
        for (int i = 0; i < order.length; i++) order[i] = i;
        for (int i = order.length - 1; i >= 1; i--) {
            int j = (int) Landform.rint(r, 0, i + 1);
            int t = order[i];
            order[i] = order[j];
            order[j] = t;
        }
        for (int k : order) {
            int i = k % SEARCH, j = k / SEARCH;
            double px = (double) (cx * SITE) + REACH + span * ((double) i + r.f64()) / (double) SEARCH;
            double pz = (double) (cz * SITE) + REACH + span * ((double) j + r.f64()) / (double) SEARCH;
            Arch found = roll < SEA_CHANCE ? sea(world, px, pz, seed) : null;
            if (found == null && roll < DESERT_CHANCE) found = desert(world, px, pz, seed);
            if (found == null && roll < BRIDGE_CHANCE) found = bridge(world, px, pz, seed);
            if (found != null) return found;
        }
        return null;
    }

    private static Column column(World world, double x, double z) {
        return world.cachedColumn((int) Math.floor(x), (int) Math.floor(z));
    }

    private static double ground(World world, double x, double z) {
        return column(world, x, z).ground;
    }

    private static boolean wet(World world, double x, double z) {
        return column(world, x, z).water != Column.DRY;
    }

    /** The direction the ground rises at a point over d blocks either way: out = {x, z}; false where it's level. */
    private static boolean uphill(World world, double x, double z, double d, double[] out) {
        double gx = ground(world, x + d, z) - ground(world, x - d, z);
        double gz = ground(world, x, z + d) - ground(world, x, z - d);
        double len = Ops.hypot(gx, gz);
        if (!(len > 1.0)) return false;
        out[0] = gx / len;
        out[1] = gz / len;
        return true;
    }

    /** A sea arch at a waterline point of a cliffed coast. */
    private static Arch sea(World world, double x0, double z0, long seed) {
        double g = ground(world, x0, z0);
        if (!(g >= SEA - 5.0 && g <= SEA)) return null;
        double[] m = world.mapPoint((int) Math.floor(x0), (int) Math.floor(z0));
        if (cliffed(world.seed(), m[0], m[1]) < 0.6) return null;
        if (column(world, x0, z0).peak == 2) return null;
        for (Peaks.Peak v : Peaks.near(world, m[0], m[1]))
            if (v.kind() == Peaks.Kind.VOLCANO || v.kind() == Peaks.Kind.ISLAND) return null;
        double[] in = new double[2];
        if (!uphill(world, x0, z0, 8.0, in)) return null;
        double ix = in[0], iz = in[1];
        double px = x0, pz = z0;
        for (int k = 0; k < 24; k++) {
            if (ground(world, px + ix * 2.0, pz + iz * 2.0) >= SEA) break;
            px += ix * 2.0;
            pz += iz * 2.0;
        }
        if (ground(world, px + ix * 2.0, pz + iz * 2.0) < SEA) return null;
        double top = Math.max(ground(world, px + ix * 18.0, pz + iz * 18.0), ground(world, px + ix * 32.0, pz + iz * 32.0));
        if (top < SEA + 9.0) return null;
        for (double d : new double[] {22.0, 40.0, 64.0, 96.0}) {
            Column c = column(world, px + ix * -d, pz + iz * -d);
            if (!((double) c.ground < SEA - 1.0 && c.water == Column.DRY)) return null;
        }
        for (double d : new double[] {0.0, 10.0, 20.0})
            if (wet(world, px + ix * d, pz + iz * d)) return null;
        Ops.Rng r = new Ops.Rng(seed);
        double rise = r.uniform(0.85, 1.3);
        double thick = r.uniform(4.0, 7.0);
        double radius = Ops.clamp((top - SEA_BASE) / rise - thick / 2.0, 7.0, 18.0);
        double back = -radius * r.uniform(0.3, 0.6);
        double cx = px + ix * back, cz = pz + iz * back;
        double breadth = r.uniform(5.0, 4.0 + radius * 0.5);
        double f0 = ground(world, cx + ix * radius, cz + iz * radius), f1 = ground(world, cx + ix * -radius, cz + iz * -radius);
        if (f0 > SEA_BASE + radius * rise - thick || f1 > SEA_BASE + radius * rise - thick) return null;
        double square = r.uniform(2.0, 2.8);
        double floor = Math.min(Math.min(f0, f1), ground(world, cx, cz)) - 6.0;
        return new Arch(Kind.SEA, cx, cz, ix, iz, SEA_BASE, radius, thick, breadth, rise, square, f0, f1, floor, r.nextU64());
    }

    /** A desert arch: a window worn through a fin of the hot country's rock, the fin's crest left as its span. */
    private static Arch desert(World world, double x0, double z0, long seed) {
        Column c = column(world, x0, z0);
        if (arid(c.temperature) < 0.5) return null;
        double a = jointAngle(world.seed());
        double nx = -Math.sin(a), nz = Math.cos(a);
        // onto the highest ground across the joints within half their spacing (the last of equals, as max_by)
        double px = x0, pz = z0, best = Double.NEGATIVE_INFINITY;
        for (int s = -13; s <= 13; s++) {
            double qx = x0 + nx * s, qz = z0 + nz * s;
            double gq = ground(world, qx, qz);
            if (gq >= best) {
                best = gq;
                px = qx;
                pz = qz;
            }
        }
        double crest = ground(world, px, pz);
        if (crest < SEA + 8.0 || wet(world, px, pz)) return null;
        double gp = ground(world, px + nx * FIN_SIDE, pz + nz * FIN_SIDE), gm = ground(world, px - nx * FIN_SIDE, pz - nz * FIN_SIDE);
        double drop = Math.min(crest - gp, crest - gm);
        double riseOver = crest - Math.min(gp, gm);
        if (drop < 9.0 || riseOver > 26.0) return null;
        double dx = Math.cos(a), dz = Math.sin(a);
        Ops.Rng r = new Ops.Rng(seed);
        double foot = Math.max(gp, gm);
        double base = foot + r.uniform(1.0, 3.0);
        double crown = r.uniform(2.5, 4.5);
        double rise = r.uniform(0.55, 1.0);
        double inner = Math.min((crest - crown - base) / rise, r.uniform(5.0, 11.0));
        if (inner < 4.0) return null;
        for (double s : new double[] {inner * 0.5, inner, inner + 4.0})
            for (double side : new double[] {1.0, -1.0})
                if (ground(world, px + dx * (s * side), pz + dz * (s * side)) < crest - 3.0) return null;
        double thick = 2.0;
        for (double side : new double[] {1.0, -1.0}) {
            double along = (inner + thick / 2.0) * side;
            if (ground(world, px + dx * along, pz + dz * along) <= base + inner * rise) return null;
        }
        double square = r.uniform(2.0, 2.6);
        return new Arch(Kind.DESERT, px, pz, dx, dz, base, inner + thick / 2.0, thick, FIN_WINDOW, rise, square, foot, foot,
                foot - 6.0, r.nextU64());
    }

    /** A natural bridge over a stream in a gorge, from wall to wall. */
    private static Arch bridge(World world, double x0, double z0, long seed) {
        double px = x0, pz = z0;
        for (int k = 0; k < 4; k++) {
            double d = column(world, px, pz).toWater;
            if (d <= 0.0) break;
            if (d > 24.0) return null;
            double gx = (double) column(world, px + 2.0, pz).toWater - (double) column(world, px - 2.0, pz).toWater;
            double gz = (double) column(world, px, pz + 2.0).toWater - (double) column(world, px, pz - 2.0).toWater;
            double len = Ops.hypot(gx, gz);
            if (len < 0.5) return null;
            px += -gx / len * (d + 1.0);
            pz += -gz / len * (d + 1.0);
        }
        Column c = column(world, px, pz);
        if (c.water == Column.DRY || c.channel == -1 || (double) c.water < SEA + 8.0) return null;
        double level = c.water;
        double[] ac = new double[2];
        if (!uphill(world, px, pz, 6.0, ac)) return null;
        double ax = ac[0], az = ac[1];
        double base = level + 3.0;
        double a1 = wall(world, px, pz, ax, az, base, 1.0), a2 = wall(world, px, pz, ax, az, base, -1.0);
        if (Double.isNaN(a1) || Double.isNaN(a2)) return null;
        double off = (a1 - a2) / 2.0;
        double cx = px + ax * off, cz = pz + az * off;
        double inner = (a1 + a2) / 2.0;
        Ops.Rng r = new Ops.Rng(seed);
        double thick = r.uniform(3.0, 5.0);
        double radius = inner + thick / 2.0;
        if (!(inner >= 3.5 && inner <= 13.0)) return null;
        double top = Math.min(ground(world, cx + ax * (radius + 4.0), cz + az * (radius + 4.0)),
                ground(world, cx + ax * (-radius - 4.0), cz + az * (-radius - 4.0)));
        if (top < base + 10.0) return null;
        double[][] sides = {{a1, 1.0}, {a2, -1.0}};
        for (double[] sd : sides) {
            double along = (sd[0] + 3.0) * sd[1];
            if (ground(world, px + ax * along, pz + az * along) < base + 0.6 * (top - base)) return null;
        }
        double rise = Ops.clamp((top - base - thick) / radius, 0.5, 1.2);
        if (base + radius * rise + thick / 2.0 > top + 1.0) return null;
        double lx = -az, lz = ax;
        double breadth = r.uniform(4.0, 8.0);
        for (double b : new double[] {-breadth, breadth})
            if (!wet(world, px + lx * b, pz + lz * b)) return null;
        double square = r.uniform(2.2, 3.0);
        return new Arch(Kind.BRIDGE, cx, cz, ax, az, base, radius, thick, breadth, rise, square, base, base, level - 4.0,
                r.nextU64());
    }

    /** Out to a gorge's wall: the first ground standing over the springing line, 1 to 14 blocks; NaN for none. */
    private static double wall(World world, double px, double pz, double ax, double az, double base, double side) {
        for (int s = 1; s <= 14; s++) {
            double along = s * side;
            if (ground(world, px + ax * along, pz + az * along) >= base + 1.0) return s;
        }
        return Double.NaN;
    }

    private record Key(World world, int cx, int cz) {}

    private static final Object NO_ARCH = new Object();
    private static final ThreadLocal<HashMap<Key, Object>> CACHE = ThreadLocal.withInitial(HashMap::new);

    /** The arch whose cell holds block column x z, or null, from a small per-thread cache. */
    public static Arch near(World world, int x, int z) {
        int cx = Math.floorDiv(x, SITE), cz = Math.floorDiv(z, SITE);
        HashMap<Key, Object> c = CACHE.get();
        Key key = new Key(world, cx, cz);
        Object v = c.get(key);
        if (v != null) return v == NO_ARCH ? null : (Arch) v;
        Arch a = site(world, cx, cz);
        if (c.size() > 4096) c.clear();
        c.put(key, a == null ? NO_ARCH : a);
        return a;
    }

    private double ringR(double u, double h) {
        return Math.pow(Math.pow(Math.abs(u), square) + Math.pow(Math.abs(h), square), 1.0 / square);
    }

    /** How far (blocks) a point lies inside the rock: positive in it. */
    public double solid(double x, double y, double z) {
        double dx = x - centreX, dz = z - centreZ;
        double u = dx * dirX + dz * dirZ, v = -dx * dirZ + dz * dirX, h = (y - base) / rise;
        if (kind == Kind.DESERT || Math.abs(u) > REACH || Math.abs(v) > REACH || y < floor) return -REACH;
        double r, theta;
        if (h >= 0.0) {
            r = ringR(u, h);
            theta = Math.atan2(h, Math.abs(u));
        } else {
            r = Math.abs(u);
            theta = 0.0;
        }
        double side = u >= 0.0 ? 0.0 : 7.0;
        double lumpy = 1.0 + 0.3 * Ops.perlin(seed, theta * 1.7 + side, 0.37);
        double thk = thick * lumpy * (1.0 + 0.25 * (1.0 - theta / (Math.PI / 2.0)));
        double ring = thk / 2.0 - Math.abs(r - radius);
        double br = breadth * (0.8 + 0.2 * Math.cos(theta)) * (1.0 + 0.2 * Ops.perlin(seed ^ 2L, theta * 2.0, 1.3));
        double rock = Math.min(ring, br / 2.0 - Math.abs(v));
        for (int k = 0; k < 2; k++) {
            double foot = k == 0 ? radius : -radius;
            double d = Ops.hypot(u - foot, v * 0.8);
            double above = y - (k == 0 ? foot0 : foot1);
            if (above > 7.0) continue;
            double flare = Math.min(1.0 - above / 7.0, 1.0);
            rock = Math.max(rock, Math.min(Math.min(thick * 0.6 + 3.5 * flare, radius * 0.6) - d, 7.0 - above));
        }
        double rough = 0.8 * Ops.perlin(seed ^ 1L, (u + v) * 0.25, y * 0.25);
        return rock + rough;
    }

    /** How far (blocks) a point lies inside the hole under the ring: positive in it. */
    public double opening(double x, double y, double z) {
        double dx = x - centreX, dz = z - centreZ;
        double u = dx * dirX + dz * dirZ, v = -dx * dirZ + dz * dirX, h = (y - base) / rise;
        if (h < 0.0 || Math.abs(u) > REACH || Math.abs(v) > REACH) return -REACH;
        double inner = radius - thick * 0.5;
        return Math.min(inner - ringR(u, h), breadth / 2.0 + 1.0 - Math.abs(v));
    }

    /** Whether a column is under the arch's rock (for bare rock there, not grass or sand). */
    public boolean covers(double x, double z) {
        double dx = x - centreX, dz = z - centreZ;
        double u = dx * dirX + dz * dirZ, v = -dx * dirZ + dz * dirX;
        return Math.abs(u) <= radius + thick + 3.0 && Math.abs(v) <= breadth / 2.0 + 3.0;
    }

    /** The arches with their cells inside a square (world blocks), for the preview and tests. */
    public static List<Arch> sites(World world, int x0, int z0, int x1, int z1) {
        List<Arch> out = new ArrayList<>();
        for (int cz = Math.floorDiv(z0, SITE); cz <= Math.floorDiv(z1, SITE); cz++)
            for (int cx = Math.floorDiv(x0, SITE); cx <= Math.floorDiv(x1, SITE); cx++) {
                Arch a = site(world, cx, cz);
                if (a != null) out.add(a);
            }
        return out;
    }

    static double cliffed(long seed, double x, double z) {
        return smooth(0.0, 0.35, Ops.fbm(seed ^ 0xC058L, x, z, 2000.0, 2));
    }

    static double arid(double temperature) {
        return smooth(0.48, 0.6, temperature);
    }

    static double jointAngle(long seed) {
        return Math.PI * (double) (Ops.mix(seed, 0xA29L) >>> 11) / (double) (1L << 53);
    }
}
