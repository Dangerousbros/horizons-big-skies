package horizons.ranges.map;

import static horizons.ranges.map.Ops.smooth;

/** The climate at a column (port of climate.rs). */
public final class Climate {
    private Climate() {}

    static final double WARP = 180.0, WARP_PERIOD = 900.0;
    static final double TEMPERATURE = 0.15, TEMPERATURE_PERIOD = 700.0;
    static final double HUMIDITY = 0.2, HUMIDITY_PERIOD = 600.0;
    static final double WEIRDNESS = 0.55, WEIRDNESS_PERIOD = 500.0;
    static final double WEIRD_MIN = 0.06;
    static final double EROSION = 0.15, EROSION_PERIOD = 400.0;
    static final double DRY0 = 0.05, DRY1 = 0.08, DRY2 = 2400.0;
    static final double DRY_WARP0 = 420.0, DRY_WARP1 = 1500.0;
    static final double DRY_MID0 = 0.07, DRY_MID1 = 650.0;
    static final double LEE = 0.15, LEE_SLOPE = 0.15;
    static final double HOLLOW = 0.12, HOLLOW_DEPTH = 40.0, HOLLOW_RING = 6.0;

    /** Temperature, humidity, weirdness, erosion, dry temperature, dry humidity, into out[0..6]. */
    public static void mosaic(long s, Tile tile, double px, double pz, double mi, double mj, double[] out) {
        final int N = Tile.N;
        final double CELL = Tile.CELL;
        double wi = mi + WARP / CELL * fbm(s ^ 0xC1A1L, px, pz, WARP_PERIOD, 3);
        double wj = mj + WARP / CELL * fbm(s ^ 0xC1A2L, px, pz, WARP_PERIOD, 3);
        double mapT = Ops.bilinear(tile.temperature, N, wi, wj), mapH = Ops.bilinear(tile.humidity, N, wi, wj);
        double t = mapT + TEMPERATURE * fbm(s ^ 0xC1A3L, px, pz, TEMPERATURE_PERIOD, 3);
        double h = mapH + HUMIDITY * fbm(s ^ 0xC1A4L, px, pz, HUMIDITY_PERIOD, 3);
        double dryT = mapT + DRY0 * fbm(s ^ 0xC1A8L, px, pz, DRY2, 2);
        double hi = wi + DRY_WARP0 / CELL * fbm(s ^ 0xC1ADL, px, pz, DRY_WARP1, 3);
        double hj = wj + DRY_WARP0 / CELL * fbm(s ^ 0xC1AEL, px, pz, DRY_WARP1, 3);
        double dryH = Ops.bilinear(tile.humidity, N, hi, hj) + DRY1 * fbm(s ^ 0xC1A9L, px, pz, DRY2, 2)
                + DRY_MID0 * fbm(s ^ 0xC1ACL, px, pz, DRY_MID1, 3);
        float[] hg = tile.height;
        double ground = Ops.bilinear(hg, N, mi, mj);
        double land = smooth(0.0, 3.0, ground);
        if (land > 0.0) {
            double east = (Ops.bilinear(hg, N, mi, mj + 4.0) - Ops.bilinear(hg, N, mi, mj - 4.0)) / (8.0 * CELL);
            double r = HOLLOW_RING;
            double around = 0.25 * (Ops.bilinear(hg, N, mi - r, mj) + Ops.bilinear(hg, N, mi + r, mj)
                    + Ops.bilinear(hg, N, mi, mj - r) + Ops.bilinear(hg, N, mi, mj + r));
            double lee = LEE * smooth(0.0, LEE_SLOPE, -east);
            h += land * (HOLLOW * smooth(0.0, HOLLOW_DEPTH, around - ground) - lee);
            dryH -= land * lee;
        }
        double w = Ops.bilinear(tile.weirdness, N, mi, mj) + WEIRDNESS * fbm(s ^ 0xC1A5L, px, pz, WEIRDNESS_PERIOD, 3);
        w = w < 0.0 ? Math.min(w, -WEIRD_MIN) : Math.max(w, WEIRD_MIN);
        double e = Ops.bilinear(tile.erosion, N, mi, mj) + EROSION * fbm(s ^ 0xC1A7L, px, pz, EROSION_PERIOD, 2);
        out[0] = Ops.clamp(t, -1.0, 1.0);
        out[1] = Ops.clamp(h, -1.0, 1.0);
        out[2] = Ops.clamp(w, -1.0, 1.0);
        out[3] = Ops.clamp(e, -1.0, 1.0);
        out[4] = Ops.clamp(dryT, -1.0, 1.0);
        out[5] = Ops.clamp(dryH, -1.0, 1.0);
    }

    private static final double[] DX = new double[16], DZ = new double[16];

    static {
        // cos and sin of k * 22.5 degrees, as the Rust const table (f64 literals of f32-ish precision)
        double[] c = {1.0, 0.9238795, 0.70710677, 0.38268343, 0.0, -0.38268343, -0.70710677, -0.9238795};
        for (int k = 0; k < 16; k++) {
            int a = k % 16, b = (k + 12) % 16;
            DX[k] = a < 8 ? c[a] : -c[a - 8];
            DZ[k] = b < 8 ? c[b] : -c[b - 8];
        }
    }

    private static double g(long seed, long i, long k, double dx, double dz) {
        int d = (int) (Ops.mix3(seed, i, k) >>> 60);
        return DX[d] * dx + DZ[d] * dz;
    }

    static double gradient(long seed, double x, double z) {
        double xf = Math.floor(x), zf = Math.floor(z);
        long xi = (long) xf, zi = (long) zf;
        double fx = x - xf, fz = z - zf;
        double u = fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0);
        double v = fz * fz * fz * (fz * (fz * 6.0 - 15.0) + 10.0);
        double g00 = g(seed, xi, zi, fx, fz);
        double a = g00 + u * (g(seed, xi + 1, zi, fx - 1.0, fz) - g00);
        double g01 = g(seed, xi, zi + 1, fx, fz - 1.0);
        double b = g01 + u * (g(seed, xi + 1, zi + 1, fx - 1.0, fz - 1.0) - g01);
        return (a + v * (b - a)) * 1.414;
    }

    static double fbm(long seed, double x, double z, double period, int octaves) {
        double amp = 1.0, norm = 0.0, acc = 0.0, f = 1.0 / period;
        for (int o = 0; o < octaves; o++) {
            acc += amp * gradient(seed + (long) o * 0x9E37L, x * f, z * f);
            norm += amp;
            amp *= 0.5;
            f *= 2.0;
        }
        return acc / norm;
    }

    /** The sea's humidity near land, made the land's (climate.rs spread_to_sea). */
    static void spreadToSea(float[] values, boolean[] land, int n, int cells) {
        boolean[] filled = land.clone();
        int[][] nb = {{-1, 0}, {1, 0}, {0, -1}, {0, 1}};
        for (int it = 0; it < cells; it++) {
            boolean[] next = filled.clone();
            float[] out = values.clone();
            final boolean[] was = filled;
            // each row reads the last round and writes only its own cells, so the rows go in parallel
            Ops.rows(n, (from, to) -> {
                for (int i = from; i < to; i++)
                    for (int j = 0; j < n; j++) {
                        int c = i * n + j;
                        if (was[c]) continue;
                        float sum = 0f, k = 0f;
                        for (int[] d : nb) {
                            int a = i + d[0], b = j + d[1];
                            if (a >= 0 && b >= 0 && a < n && b < n && was[a * n + b]) {
                                sum += values[a * n + b];
                                k += 1f;
                            }
                        }
                        if (k > 0f) {
                            out[c] = sum / k;
                            next[c] = true;
                        }
                    }
            });
            System.arraycopy(out, 0, values, 0, values.length);
            filled = next;
        }
    }
}
