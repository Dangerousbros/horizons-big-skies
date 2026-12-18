package horizons.ranges.map;

import static horizons.ranges.map.Ops.smooth;

/** Tropical and mushroom islands (port of isles.rs, the parts `World.column` reads). */
public final class Isles {
    private Isles() {}

    static final double CELL = 800.0, SHARE = 0.75, MARGIN = 320.0;
    public static final double WARM0 = 0.15, WARM1 = 0.3;
    public static final double OPEN0 = -3.0, OPEN1 = -8.0;
    static final double SHALLOWS0 = 28.0, SHALLOWS1 = 80.0;
    static final double MUSH0 = 2000.0, MUSH1 = 0.8, MUSH2 = 600.0;
    static final double TAU = 2.0 * Math.PI;

    /** An island: islets (x, z, r, hill each), an optional ring, its centre. */
    static final class Isle {
        double[] islets = new double[32];
        int count;
        boolean ring;
        double rcx, rcz, radius, half, g0, g1;
        double cx, cz;
        boolean mushroom;

        void add(double x, double z, double r, double hill) {
            if (count * 4 + 4 > islets.length) islets = java.util.Arrays.copyOf(islets, islets.length * 2);
            islets[count * 4] = x;
            islets[count * 4 + 1] = z;
            islets[count * 4 + 2] = r;
            islets[count * 4 + 3] = hill;
            count++;
        }
    }

    interface Suits {
        boolean at(double x, double z);
    }

    static double unit(long seed, long i, long j, long salt) {
        return (double) (Ops.mix4(seed ^ 0x15E5L, i, j, salt) >>> 11) / (double) (1L << 53);
    }

    private static void lobed(Isle isle, long seed, long i, long j) {
        int n0 = isle.count;
        double[] v = isle.islets.clone();
        for (int n = 0; n < n0; n++) {
            double sx = v[n * 4], sz = v[n * 4 + 1], sr = v[n * 4 + 2], sh = v[n * 4 + 3];
            if (!(sr > 14.0)) continue;
            final int nn = n;
            long lobes = 1 + (long) (unit(seed, i, j, 100 + 8L * nn) * 3.0);
            for (long l = 0; l < lobes; l++) {
                double a = TAU * unit(seed, i, j, 100 + 8L * nn + 1 + 2 * l);
                double d = sr * (0.6 + 0.4 * unit(seed, i, j, 100 + 8L * nn + 2 + 2 * l));
                isle.add(sx + d * Math.cos(a), sz + d * Math.sin(a), sr * (0.5 + 0.4 * unit(seed, i, j, 100 + 8L * nn + 7)), sh * 0.6);
            }
        }
    }

    static Isle cell(long seed, long i, long j) {
        if (unit(seed, i, j, 0) > SHARE) return null;
        double x0 = i * CELL, z0 = j * CELL;
        double cx = x0 + MARGIN + (CELL - 2.0 * MARGIN) * unit(seed, i, j, 1);
        double cz = z0 + MARGIN + (CELL - 2.0 * MARGIN) * unit(seed, i, j, 2);
        double kind = unit(seed, i, j, 3);
        Isle isle = new Isle();
        isle.cx = cx;
        isle.cz = cz;
        if (kind < 0.14) {
            double r = 90.0 + 30.0 * unit(seed, i, j, 10);
            double hill = 16.0 + 14.0 * unit(seed, i, j, 12);
            isle.add(cx, cz, r, hill);
            lobed(isle, seed, i, j);
        } else if (kind < 0.42) {
            double r = 25.0 + 50.0 * unit(seed, i, j, 10);
            double hill = 2.5 + (3.0 + 11.0 * unit(seed, i, j, 12)) * (r / 75.0) * (unit(seed, i, j, 11) < 0.65 ? 1.0 : 0.4);
            isle.add(cx, cz, r, hill);
            lobed(isle, seed, i, j);
        } else if (kind < 0.76) {
            int n = 3 + (int) (unit(seed, i, j, 10) * 4.0);
            for (int k = 0; k < n; k++) {
                double a = TAU * unit(seed, i, j, 10 + 1 + 4L * k);
                double d = k == 0 ? 0.0 : 50.0 + 90.0 * unit(seed, i, j, 10 + 2 + 4L * k);
                double r = 9.0 + 22.0 * unit(seed, i, j, 10 + 3 + 4L * k);
                double hill = unit(seed, i, j, 10 + 4 + 4L * k) < 0.4 ? 2.0 + 6.0 * (r / 31.0) : 0.0;
                isle.add(cx + d * Math.cos(a), cz + d * Math.sin(a), r, hill);
            }
            lobed(isle, seed, i, j);
        } else {
            double radius = 55.0 + 50.0 * unit(seed, i, j, 10);
            double half = 5.0 + 4.0 * unit(seed, i, j, 11);
            int n = 2 + (int) (unit(seed, i, j, 12) * 3.0);
            for (int k = 0; k < n; k++) {
                double a = TAU * unit(seed, i, j, 10 + 3 + 2L * k);
                isle.add(cx + radius * Math.cos(a), cz + radius * Math.sin(a), half * (1.6 + 0.8 * unit(seed, i, j, 10 + 4 + 2L * k)), 1.5);
            }
            double g0 = TAU * unit(seed, i, j, 19);
            double g1 = unit(seed, i, j, 18) < 0.5 ? g0 + 2.0 + 2.0 * unit(seed, i, j, 17) : g0;
            isle.ring = true;
            isle.rcx = cx;
            isle.rcz = cz;
            isle.radius = radius;
            isle.half = half;
            isle.g0 = g0;
            isle.g1 = g1;
        }
        return isle;
    }

    static Isle mushroomCell(long seed, long i, long j) {
        long s = seed ^ 0x3D5AL;
        if (unit(s, i, j, 0) > MUSH1) return null;
        double x0 = i * MUSH0, z0 = j * MUSH0;
        double cx = x0 + MUSH2 + (MUSH0 - 2.0 * MUSH2) * unit(s, i, j, 1);
        double cz = z0 + MUSH2 + (MUSH0 - 2.0 * MUSH2) * unit(s, i, j, 2);
        double r = 55.0 + 45.0 * unit(s, i, j, 3);
        Isle isle = new Isle();
        isle.cx = cx;
        isle.cz = cz;
        isle.mushroom = true;
        isle.add(cx, cz, r, 5.0 + 9.0 * unit(s, i, j, 4));
        long lobes = 2 + (long) (unit(s, i, j, 5) * 2.0);
        for (long l = 0; l < lobes; l++) {
            double a = TAU * unit(s, i, j, 6 + 2 * l);
            double d = r * (0.55 + 0.35 * unit(s, i, j, 7 + 2 * l));
            isle.add(cx + d * Math.cos(a), cz + d * Math.sin(a), r * (0.45 + 0.3 * unit(s, i, j, 20 + l)), 3.0 + 4.0 * unit(s, i, j, 30 + l));
        }
        return isle;
    }

    static double profile(double din, double out, double top, double hill) {
        if (din > 0.0) return 62.0 + 1.6 * smooth(0.0, 6.0, din) + hill * smooth(8.0, Math.max(top, 14.0), din);
        return 61.5 - smooth(4.0, 9.0, out) - 14.5 * smooth(SHALLOWS0, SHALLOWS1, out);
    }

    /** out = {ground, inland, mushroom(0/1)}; false where none. */
    static boolean ground(long seed, double px, double pz, Suits suits, Suits deepSea, double[] out) {
        long mi = (long) Math.floor(px / MUSH0), mj = (long) Math.floor(pz / MUSH0);
        Isle m = mushroomCell(seed, mi, mj);
        if (m != null && Ops.hypot(px - m.cx, pz - m.cz) < 340.0 && deepSea.at(m.cx, m.cz) && isleGround(seed, m, px, pz, out)) {
            out[2] = 1.0;
            return true;
        }
        long i = (long) Math.floor(px / CELL), j = (long) Math.floor(pz / CELL);
        double fx = px / CELL - i, fz = pz / CELL - j;
        double near = 460.0 / CELL;
        boolean found = false;
        double bg = 0, bk = 0;
        double[] tmp = new double[3];
        for (long dj = -1; dj <= 1; dj++)
            for (long di = -1; di <= 1; di++) {
                if (!close(fx, di, near) || !close(fz, dj, near)) continue;
                Isle isle = cell(seed, i + di, j + dj);
                if (isle == null) continue;
                if (!suits.at(isle.cx, isle.cz)) continue;
                if (isleGround(seed, isle, px, pz, tmp)) {
                    if (!found) {
                        bg = tmp[0];
                        bk = tmp[1];
                        found = true;
                    } else {
                        bg = Math.max(bg, tmp[0]);
                        bk = Math.max(bk, tmp[1]);
                    }
                }
            }
        if (!found) return false;
        out[0] = bg;
        out[1] = bk;
        out[2] = 0.0;
        return true;
    }

    private static boolean close(double f, long d, double near) {
        return d == 0 || (d < 0 && f < near) || (d > 0 && 1.0 - f < near);
    }

    private static double wobble(long seed, double px, double pz, double r) {
        return 1.0 + 0.3 * Ops.fbm(seed ^ 0x15E6L, px, pz, 28.0 + r, 3);
    }

    static boolean isleGround(long seed, Isle isle, double px, double pz, double[] out) {
        double best = Double.NEGATIVE_INFINITY;
        double inland = 0.0;
        for (int k = 0; k < isle.count; k++) {
            double sx = isle.islets[k * 4], sz = isle.islets[k * 4 + 1], sr = isle.islets[k * 4 + 2], sh = isle.islets[k * 4 + 3];
            double d = Ops.hypot(px - sx, pz - sz);
            if (d > sr * 1.4 + SHALLOWS1) continue;
            double dw = d / wobble(seed, px, pz, sr);
            best = Math.max(best, profile(sr - dw, Math.max(dw - sr, 0.0), 0.8 * sr, sh));
            inland = Math.max(inland, sr - dw);
        }
        if (isle.ring) {
            double d = Ops.hypot(px - isle.rcx, pz - isle.rcz);
            if (d < isle.radius + isle.half * 1.3 + SHALLOWS1) {
                double radius = isle.radius * (1.0 + 0.12 * Ops.fbm(seed ^ 0x15E8L, px, pz, 70.0, 2));
                double half = isle.half * (0.35 + 1.3 * Ops.clamp(0.5 + Ops.fbm(seed ^ 0x15E9L, px, pz, 55.0, 2), 0.0, 1.0));
                double off = (d - radius) / wobble(seed, px, pz, half);
                double ang = Math.atan2(pz - isle.rcz, px - isle.rcx);
                boolean pass = false;
                for (double g : new double[] {isle.g0, isle.g1}) {
                    double da = Ops.remEuclid(ang - g + Math.PI, TAU) - Math.PI;
                    if (Math.abs(da * radius) < 5.0) pass = true;
                }
                double rim = pass ? 58.5 : profile(half - Math.abs(off), Math.max(Math.abs(off) - half, 0.0), half, 0.0);
                best = Math.max(best, rim);
                if (!pass) inland = Math.max(inland, half - Math.abs(off));
                if (off < 0.0) best = Math.max(best, 60.5 + 0.3 * Ops.fbm(seed ^ 0x15E7L, px, pz, 40.0, 2));
            }
        }
        if (!Double.isFinite(best)) return false;
        out[0] = best;
        out[1] = Math.max(inland, 0.0);
        return true;
    }
}
