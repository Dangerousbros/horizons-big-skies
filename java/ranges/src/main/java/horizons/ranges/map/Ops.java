package horizons.ranges.map;

import java.util.Arrays;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinWorkerThread;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.stream.IntStream;

/**
 * Grid tools for the map (port of ops.rs): a seeded random source, smooth lattice noise, distance transforms and the
 * filters the map is made with. Square grids, row-major (z rows of x).
 */
public final class Ops {
    private Ops() {}

    /** Use Math.hypot (bit-faithful to Rust's f64::hypot more often) instead of sqrt(x*x+z*z) (faster). */
    public static final boolean STRICT_HYPOT = Boolean.getBoolean("ranges.strictHypot");

    public static double hypot(double x, double z) {
        return STRICT_HYPOT ? Math.hypot(x, z) : Math.sqrt(x * x + z * z);
    }

    public static double min(double a, double b) {
        return a < b ? a : b;
    }

    public static double max(double a, double b) {
        return a > b ? a : b;
    }

    public static double clamp(double v, double lo, double hi) {
        return v < lo ? lo : (v > hi ? hi : v);
    }

    /** Rust's f64::round: half away from zero. */
    public static double round(double x) {
        if (x >= 0) {
            double t = Math.floor(x);
            return x - t >= 0.5 ? t + 1.0 : t;
        }
        double ax = -x;
        double t = Math.floor(ax);
        return -(ax - t >= 0.5 ? t + 1.0 : t);
    }

    public static double remEuclid(double a, double b) {
        double r = a % b;
        return r < 0.0 ? r + Math.abs(b) : r;
    }

    public static double smooth(double a, double b, double x) {
        double t = clamp((x - a) / (b - a), 0.0, 1.0);
        return t * t * (3.0 - 2.0 * t);
    }

    // ---- SplitMix64 ----------------------------------------------------------------------------------------------

    public static final class Rng {
        long s;

        public Rng(long seed) {
            s = seed ^ 0x9E3779B97F4A7C15L;
        }

        Rng(long raw, boolean rawState) {
            s = raw;
        }

        public long nextU64() {
            s += 0x9E3779B97F4A7C15L;
            long z = s;
            z = (z ^ (z >>> 30)) * 0xBF58476D1CE4E5B9L;
            z = (z ^ (z >>> 27)) * 0x94D049BB133111EBL;
            return z ^ (z >>> 31);
        }

        public double f64() {
            return (double) (nextU64() >>> 11) / (double) (1L << 53);
        }

        public double uniform(double a, double b) {
            return a + (b - a) * f64();
        }

        public double normal() {
            double u = Math.max(f64(), 1e-300);
            double v = f64();
            return Math.sqrt(-2.0 * Math.log(u)) * Math.cos(2.0 * Math.PI * v);
        }
    }

    private static long splitmix(long state) {
        long z = state + 0x9E3779B97F4A7C15L;
        z = (z ^ (z >>> 30)) * 0xBF58476D1CE4E5B9L;
        z = (z ^ (z >>> 27)) * 0x94D049BB133111EBL;
        return z ^ (z >>> 31);
    }

    private static long mixStep(long h, long p) {
        h ^= p;
        h = Long.rotateLeft(h * 0x1000000001B3L, 29) ^ (h >>> 17);
        return splitmix(h);
    }

    public static long mix(long... parts) {
        long h = 0x243F6A8885A308D3L;
        for (long p : parts) h = mixStep(h, p);
        return h;
    }

    public static long mix3(long a, long b, long c) {
        long h = 0x243F6A8885A308D3L;
        h = mixStep(h, a);
        h = mixStep(h, b);
        return mixStep(h, c);
    }

    public static long mix4(long a, long b, long c, long d) {
        return mixStep(mix3(a, b, c), d);
    }

    // ---- parallel rows -------------------------------------------------------------------------------------------

    /** Tile builds share half the machine, as ops.rs `rows` does. */
    static final int LIMIT = Math.max(1, Runtime.getRuntime().availableProcessors() / 2);
    /**
     * Its workers run at the low priority of the tile-ahead thread that feeds them, so a tile built while the player
     * flies yields to the game's render and server threads.
     */
    static final ForkJoinPool POOL = new ForkJoinPool(LIMIT, pool -> {
        ForkJoinWorkerThread t = ForkJoinPool.defaultForkJoinWorkerThreadFactory.newThread(pool);
        t.setName("ranges tile rows " + t.getPoolIndex());
        t.setDaemon(true);
        t.setPriority(Thread.MIN_PRIORITY + 1);
        return t;
    }, null, false);
    private static final AtomicInteger WORKERS = new AtomicInteger();

    public interface Strip {
        void run(int from, int to);
    }

    /** Runs `work` over rows [0, height) in strips, in parallel when workers are free (as ops.rs `rows`). */
    public static void rows(int height, Strip work) {
        int extra = Math.min(LIMIT - 1, height - 1);
        int taken;
        while (true) {
            int used = WORKERS.get();
            taken = Math.max(0, Math.min(extra, LIMIT - used));
            if (taken == 0 || WORKERS.compareAndSet(used, used + taken)) break;
        }
        if (taken == 0) {
            work.run(0, height);
            return;
        }
        try {
            int parts = taken + 1;
            int strip = (height + parts - 1) / parts;
            final int t = taken;
            POOL.submit(() -> IntStream.range(0, parts).parallel().forEach(p -> {
                int a = p * strip, b = Math.min(height, a + strip);
                if (a < b) work.run(a, b);
            })).join();
        } finally {
            WORKERS.addAndGet(-taken);
        }
    }

    // ---- interpolation -------------------------------------------------------------------------------------------

    static void cubic(double t, double[] w) {
        double t2 = t * t, t3 = t2 * t;
        w[0] = -0.5 * t3 + t2 - 0.5 * t;
        w[1] = 1.5 * t3 - 2.5 * t2 + 1.0;
        w[2] = -1.5 * t3 + 2.0 * t2 + 0.5 * t;
        w[3] = 0.5 * t3 - 0.5 * t2;
    }

    private static int clampI(long v, int lo, int hi) {
        return (int) (v < lo ? lo : (v > hi ? hi : v));
    }

    public static double bicubic(float[] grid, int n, double z, double x) {
        double zf = Math.floor(z), xf = Math.floor(x);
        double tz = z - zf, tx = x - xf;
        double tz2 = tz * tz, tz3 = tz2 * tz, tx2 = tx * tx, tx3 = tx2 * tx;
        double wz0 = -0.5 * tz3 + tz2 - 0.5 * tz, wz1 = 1.5 * tz3 - 2.5 * tz2 + 1.0,
                wz2 = -1.5 * tz3 + 2.0 * tz2 + 0.5 * tz, wz3 = 0.5 * tz3 - 0.5 * tz2;
        double wx0 = -0.5 * tx3 + tx2 - 0.5 * tx, wx1 = 1.5 * tx3 - 2.5 * tx2 + 1.0,
                wx2 = -1.5 * tx3 + 2.0 * tx2 + 0.5 * tx, wx3 = 0.5 * tx3 - 0.5 * tx2;
        long zi = (long) zf, xi = (long) xf;
        int last = n - 1;
        int x0 = clampI(xi - 1, 0, last), x1 = clampI(xi, 0, last), x2 = clampI(xi + 1, 0, last), x3 = clampI(xi + 2, 0, last);
        double acc = 0.0;
        for (int a = 0; a < 4; a++) {
            int row = clampI(zi - 1 + a, 0, last) * n;
            double r = 0.0;
            r += wx0 * grid[row + x0];
            r += wx1 * grid[row + x1];
            r += wx2 * grid[row + x2];
            r += wx3 * grid[row + x3];
            double wz = a == 0 ? wz0 : a == 1 ? wz1 : a == 2 ? wz2 : wz3;
            acc += wz * r;
        }
        return acc;
    }

    public static double bilinear(float[] grid, int n, double z, double x) {
        double last = n - 1;
        z = clamp(z, 0.0, last);
        x = clamp(x, 0.0, last);
        int z0 = (int) Math.floor(z), x0 = (int) Math.floor(x);
        int z1 = Math.min(z0 + 1, n - 1), x1 = Math.min(x0 + 1, n - 1);
        double fz = z - z0, fx = x - x0;
        return (grid[z0 * n + x0] * (1.0 - fx) + grid[z0 * n + x1] * fx) * (1.0 - fz)
                + (grid[z1 * n + x0] * (1.0 - fx) + grid[z1 * n + x1] * fx) * fz;
    }

    // ---- lattice noise over a grid --------------------------------------------------------------------------------

    public static double[] smoothNoise(Rng rng, int n, double worldKm, double periodKm, int octaves, double gain) {
        double[] total = new double[n * n];
        double amp = 1.0, norm = 0.0, period = periodKm;
        for (int o = 0; o < octaves; o++) {
            int cells = Math.max((int) round(worldKm / period) + 3, 2);
            float[] lattice = new float[cells * cells];
            for (int i = 0; i < lattice.length; i++) lattice[i] = (float) rng.normal();
            int[][] ti = new int[n][4];
            double[][] tw = new double[n][4];
            for (int i = 0; i < n; i++) {
                double at = 1.0 + i * (cells - 3.0) / (n - 1.0);
                double floor = Math.floor(at);
                cubic(at - floor, tw[i]);
                for (int j = 0; j < 4; j++) ti[i][j] = clampI((long) floor - 1 + j, 0, cells - 1);
            }
            final double a0 = amp;
            final int cl = cells;
            rows(n, (from, to) -> {
                for (int z = from; z < to; z++) {
                    int[] iz = ti[z];
                    double[] wz = tw[z];
                    for (int x = 0; x < n; x++) {
                        int[] ix = ti[x];
                        double[] wx = tw[x];
                        double acc = 0.0;
                        for (int a = 0; a < 4; a++) {
                            double r = 0.0;
                            int row = iz[a] * cl;
                            for (int b = 0; b < 4; b++) r += wx[b] * lattice[row + ix[b]];
                            acc += wz[a] * r;
                        }
                        total[z * n + x] += a0 * acc;
                    }
                }
            });
            norm += amp;
            amp *= gain;
            period /= 2.0;
        }
        double peak = 0.0;
        for (int i = 0; i < total.length; i++) {
            total[i] /= norm;
            peak = Math.max(peak, Math.abs(total[i]));
        }
        for (int i = 0; i < total.length; i++) total[i] /= peak + 1e-9;
        return total;
    }

    // ---- distance transform ------------------------------------------------------------------------------------

    /** Exact Euclidean distance (cells) from each true cell to the nearest false one (Felzenszwalb-Huttenlocher). */
    public static double[] distance(boolean[] mask, int n) {
        final double INF = 1e20;
        double[] g = new double[n * n];
        for (int i = 0; i < n * n; i++) g[i] = mask[i] ? INF : 0.0;
        // each line's pass is on its own, so the columns, then the rows, go by strips in parallel
        rows(n, (from, to) -> {
            double[] f = new double[n], d = new double[n], zb = new double[n + 1];
            int[] v = new int[n];
            for (int j = from; j < to; j++) {
                for (int i = 0; i < n; i++) f[i] = g[i * n + j];
                dtPass(f, d, v, zb, n, INF);
                for (int i = 0; i < n; i++) g[i * n + j] = d[i];
            }
        });
        rows(n, (from, to) -> {
            double[] f = new double[n], d = new double[n], zb = new double[n + 1];
            int[] v = new int[n];
            for (int i = from; i < to; i++) {
                System.arraycopy(g, i * n, f, 0, n);
                dtPass(f, d, v, zb, n, INF);
                for (int j = 0; j < n; j++) g[i * n + j] = Math.sqrt(d[j]);
            }
        });
        return g;
    }

    private static double sect(double[] f, int q, int p) {
        return ((f[q] + (double) ((long) q * q)) - (f[p] + (double) ((long) p * p))) / (2.0 * ((double) q - (double) p));
    }

    private static void dtPass(double[] f, double[] d, int[] v, double[] zb, int n, double INF) {
        int k = 0;
        v[0] = 0;
        zb[0] = -INF;
        zb[1] = INF;
        for (int q = 1; q < n; q++) {
            double s = sect(f, q, v[k]);
            while (s <= zb[k]) {
                k--;
                s = sect(f, q, v[k]);
            }
            k++;
            v[k] = q;
            zb[k] = s;
            zb[k + 1] = INF;
        }
        k = 0;
        for (int q = 0; q < n; q++) {
            while (zb[k + 1] < q) k++;
            int p = v[k];
            double dq = (double) q - (double) p;
            d[q] = dq * dq + f[p];
        }
    }

    // ---- filters -------------------------------------------------------------------------------------------------

    static int reflect(long i, int n) {
        while (true) {
            if (i < 0) i = -i - 1;
            else if (i >= n) i = 2L * n - i - 1;
            else return (int) i;
        }
    }

    static double[] kernel(double sigma) {
        int r = (int) (4.0 * sigma + 0.5);
        double[] k = new double[2 * r + 1];
        double s = 0.0;
        for (int i = -r; i <= r; i++) {
            double q = i / sigma;
            k[i + r] = Math.exp(-0.5 * (q * q));
        }
        for (double v : k) s += v;
        for (int i = 0; i < k.length; i++) k[i] /= s;
        return k;
    }

    static void convolveLine(double[] src, int so, int len, double[] dst, int dOff, double[] k) {
        int radius = k.length / 2;
        for (int i = 0; i < len; i++) {
            double acc = 0.0;
            if (i >= radius && i + (k.length - radius) <= len) {
                int b = so + i - radius;
                for (int t = 0; t < k.length; t++) acc += k[t] * src[b + t];
            } else {
                for (int t = 0; t < k.length; t++) acc += k[t] * src[so + reflect((long) i + t - radius, len)];
            }
            dst[dOff + i] = acc;
        }
    }

    static double[] separable(double[] a, int n, double[] k) {
        double[] horizontal = new double[n * n];
        rows(n, (from, to) -> {
            for (int z = from; z < to; z++) convolveLine(a, z * n, n, horizontal, z * n, k);
        });
        double[] out = new double[n * n];
        rows(n, (from, to) -> {
            for (int z = from; z < to; z++) {
                int o = z * n;
                for (int tap = 0; tap < k.length; tap++) {
                    double w = k[tap];
                    int at = reflect((long) z + tap - k.length / 2, n) * n;
                    for (int x = 0; x < n; x++) out[o + x] += w * horizontal[at + x];
                }
            }
        });
        return out;
    }

    public static double[] gaussian(double[] a, int n, double sigma) {
        return separable(a, n, kernel(sigma));
    }

    public static double[] gaussianLine(double[] a, double sigma) {
        double[] out = new double[a.length];
        convolveLine(a, 0, a.length, out, 0, kernel(sigma));
        return out;
    }

    public static double[] boxMean(double[] a, int n, int size) {
        double[] k = new double[size];
        Arrays.fill(k, 1.0 / size);
        return separable(a, n, k);
    }

    public static boolean[] dilate(boolean[] m, int n) {
        boolean[] out = m.clone();
        for (int i = 0; i < n; i++)
            for (int j = 0; j < n; j++) {
                if (m[i * n + j]) continue;
                out[i * n + j] = (i > 0 && m[(i - 1) * n + j]) || (i + 1 < n && m[(i + 1) * n + j])
                        || (j > 0 && m[i * n + j - 1]) || (j + 1 < n && m[i * n + j + 1]);
            }
        return out;
    }

    public static boolean[] erode(boolean[] m, int n) {
        boolean[] out = m.clone();
        for (int i = 0; i < n; i++)
            for (int j = 0; j < n; j++) {
                if (!m[i * n + j]) continue;
                out[i * n + j] = i > 0 && m[(i - 1) * n + j] && i + 1 < n && m[(i + 1) * n + j] && j > 0
                        && m[i * n + j - 1] && j + 1 < n && m[i * n + j + 1];
            }
        return out;
    }

    /** Central differences: returns {d/dz, d/dx}. */
    public static double[][] gradient(double[] a, int n, double spacing) {
        double[] gz = new double[n * n], gx = new double[n * n];
        for (int i = 0; i < n; i++)
            for (int j = 0; j < n; j++) {
                int c = i * n + j;
                gz[c] = (i == 0 ? a[c + n] - a[c] : i == n - 1 ? a[c] - a[c - n] : (a[c + n] - a[c - n]) / 2.0) / spacing;
                gx[c] = (j == 0 ? a[c + 1] - a[c] : j == n - 1 ? a[c] - a[c - 1] : (a[c + 1] - a[c - 1]) / 2.0) / spacing;
            }
        return new double[][] {gz, gx};
    }

    /** numpy's default percentile; sorts `values` in place. */
    public static double percentile(double[] values, int len, double q) {
        if (len == 0) return 0.0;
        Arrays.sort(values, 0, len);
        double at = q * (len - 1);
        int lo = (int) Math.floor(at);
        int hi = Math.min(lo + 1, len - 1);
        return values[lo] + (values[hi] - values[lo]) * (at - lo);
    }

    public static double interp(double x, double[] xs, double[] ys) {
        if (x <= xs[0]) return ys[0];
        for (int k = 1; k < xs.length; k++) {
            if (x <= xs[k]) {
                double t = (x - xs[k - 1]) / (xs[k] - xs[k - 1]);
                return ys[k - 1] + t * (ys[k] - ys[k - 1]);
            }
        }
        return ys[ys.length - 1];
    }

    // ---- point noise ---------------------------------------------------------------------------------------------

    private static final double TAU = 2.0 * Math.PI;
    private static final double INV53 = 1.0 / (double) (1L << 53);

    private static double grad(long seed, long i, long k, double dx, double dz) {
        long h = mix3(seed, i, k);
        double a = (double) (h >>> 11) / (double) (1L << 53) * TAU;
        return Math.cos(a) * dx + Math.sin(a) * dz;
    }

    public static double perlin(long seed, double x, double z) {
        double xf = Math.floor(x), zf = Math.floor(z);
        long xi = (long) xf, zi = (long) zf;
        double fx = x - xf, fz = z - zf;
        double u = fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0);
        double v = fz * fz * fz * (fz * (fz * 6.0 - 15.0) + 10.0);
        double g00 = grad(seed, xi, zi, fx, fz);
        double a = g00 + u * (grad(seed, xi + 1, zi, fx - 1.0, fz) - g00);
        double g01 = grad(seed, xi, zi + 1, fx, fz - 1.0);
        double b = g01 + u * (grad(seed, xi + 1, zi + 1, fx - 1.0, fz - 1.0) - g01);
        return (a + v * (b - a)) * 1.414;
    }

    public static double fbm(long seed, double x, double z, double period, int octaves) {
        double amp = 1.0, norm = 0.0, acc = 0.0, f = 1.0 / period;
        for (int o = 0; o < octaves; o++) {
            acc += amp * perlin(seed + (long) o * 0x9E37L, x * f, z * f);
            norm += amp;
            amp *= 0.5;
            f *= 2.0;
        }
        return acc / norm;
    }
}
