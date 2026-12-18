package horizons.ranges.map;

import static horizons.ranges.map.Ops.fbm;
import static horizons.ranges.map.Ops.smooth;

/** Layered rock (port of tile.rs's Beds and strata). */
public final class Beds {
    static final double BED0 = 22.0, BED1 = 54.0, DIP = 0.012, RISER = 0.12, BENCH0 = 0.3, BENCH1 = 0.6;
    static final double SUMMIT0 = 110.0, SUMMIT1 = 190.0, SUMMIT2A = -0.25, SUMMIT2B = 0.15;
    static final double SHORE0 = 3.0, SHORE1 = 16.0;

    final double layered, tilt, bed, dip, bench, summit;

    private Beds(double layered, double tilt, double bed, double dip, double bench, double summit) {
        this.layered = layered;
        this.tilt = tilt;
        this.bed = bed;
        this.dip = dip;
        this.bench = bench;
        this.summit = summit;
    }

    /** Null where the country isn't layered. */
    public static Beds at(long seed, double x, double z) {
        double layered = smooth(-0.5, -0.1, fbm(seed ^ 0x57A7L, x, z, 2600.0, 2));
        if (layered <= 0.0) return null;
        double dip = Math.PI * fbm(seed ^ 0x57A8L, x, z, 9000.0, 1);
        double bed = BED0 + (BED1 - BED0) * Ops.clamp(0.5 + 0.7 * fbm(seed ^ 0x57AAL, x, z, 3000.0, 1), 0.0, 1.0);
        double bench = BENCH0 + (BENCH1 - BENCH0) * smooth(-0.3, 0.3, fbm(seed ^ 0x57ADL, x, z, 1400.0, 2));
        double summit = smooth(SUMMIT2A, SUMMIT2B, fbm(seed ^ 0x57ACL, x, z, 1700.0, 2));
        return new Beds(layered, tiltAt(seed, dip, x, z), bed, dip, bench, summit);
    }

    static double tiltAt(long seed, double dip, double x, double z) {
        return DIP * (x * Math.cos(dip) + z * Math.sin(dip)) + 7.0 * fbm(seed ^ 0x57A9L, x, z, 500.0, 2)
                + 4.0 * fbm(seed ^ 0x57ABL, x, z, 150.0, 2);
    }

    private static final double[] AROUND_X = {10.0, -10.0, 0.0, 0.0, 14.0, -14.0, 14.0, -14.0};
    private static final double[] AROUND_Z = {0.0, 0.0, 10.0, -10.0, 14.0, 14.0, -14.0, -14.0};

    /** NaN for None. */
    public double lift(long seed, double x, double z, double h, double gx, double gz) {
        if (h <= SHORE1) return Double.NaN;
        double k = Math.floor((h + tilt) / bed);
        int lower = 0;
        for (int i = 0; i < 8; i++) {
            double dx = AROUND_X[i], dz = AROUND_Z[i];
            double hn = h + gx * dx + gz * dz;
            if (Math.floor((hn + tiltAt(seed, dip, x + dx, z + dz)) / bed) <= k) {
                lower++;
                if (lower > 2) return Double.NaN;
            }
        }
        return (k + 1.0) * bed - tilt + 0.01;
    }

    /** The result of `wall`: stepped, tier, and whether a wall was found (its fields). */
    public static final class Stepped {
        public double stepped, tier;
        public boolean hasWall;
        public double u, foot, rise, height;
    }

    public void wall(double h, Stepped out) {
        if (h <= SHORE0) {
            out.stepped = h;
            out.tier = h;
            out.hasWall = false;
            return;
        }
        double v = (h + tilt) / bed;
        double fl = Math.floor(v);
        double t = v - fl;
        double r = RISER, k = bench;
        double u = Ops.clamp((t - (1.0 - r)) / r, 0.0, 1.0);
        double f = k * Math.min(t / (1.0 - r), 1.0) + (1.0 - k) * u * u * (3.0 - 2.0 * u);
        double stepped = (fl + f) * bed - tilt + 0.5 * (1.0 - r - k) * bed;
        double weight = layered * smooth(SHORE0, SHORE1, h) * (1.0 - summit * smooth(SUMMIT0, SUMMIT1, h));
        double tier = (fl + (u >= 0.5 ? 1.0 : 0.0)) * bed - tilt;
        out.hasWall = weight >= 0.5 && u > 0.0 && u < 1.0;
        if (out.hasWall) {
            out.u = u;
            out.foot = h + weight * ((fl + k) * bed - tilt + 0.5 * (1.0 - r - k) * bed - h);
            out.rise = r * bed;
            out.height = weight * (1.0 - k) * bed;
        }
        out.stepped = h + weight * (stepped - h);
        out.tier = weight >= 0.5 ? tier : h;
    }

    /** tile.rs `strata`: the stepped height alone. */
    static double strata(long seed, double x, double z, double h) {
        Beds b = at(seed, x, z);
        if (b == null) return h;
        Stepped s = new Stepped();
        b.wall(h, s);
        return s.stepped;
    }
}
