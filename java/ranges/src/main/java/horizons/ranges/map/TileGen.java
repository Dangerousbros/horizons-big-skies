package horizons.ranges.map;

import static horizons.ranges.map.Ops.smooth;
import static horizons.ranges.map.Tile.CELL;
import static horizons.ranges.map.Tile.N;
import static horizons.ranges.map.Tile.SIZE;

import java.util.Arrays;

/** Builds one tile (port of tile.rs `generate`). */
public final class TileGen {
    private TileGen() {}

    static final double KM = CELL / 1000.0;
    static final double WORLD_KM = N * KM;
    static final double MARGIN = 900.0, LAND = 0.7, WIDEST = 1250.0, PEAK = 205.0;
    static final int STEPS = 80;
    static final double UMAX = 6.0, K_ERODE = 0.115, M_EXP = 0.5, D_HILL = 0.12, DROWN = 0.2;
    static final double SAMPLE = 4.0, JOIN = 5.0;
    static final double CASCADE0 = 12.0;
    static final float CASCADE1 = 6.0f;
    static final double COLD0 = -0.05, COLD1 = -0.35, STRANDFLAT0 = 0.5, STRANDFLAT1 = 75.0;
    static final double SIDE0 = 6.0, SIDE1 = 16.0;
    static final int RELATED = 6;
    /** The channel search's shares: each strip of the parallel search takes every DEAL-th channel. */
    static final int DEAL = 64;
    static final double MOUTH_DEPTH = 4.0, MOUTH_RUN = 96.0;
    static final double HANG0 = 1.6, HANG1 = 0.15, HANG2 = 24.0, HANG3 = 6.0, HANG_HIGH = 8.0;
    static final double PLAIN0 = 64.0, PLAIN1A = 1.5, PLAIN1B = 4.5, PLAIN2A = 18.0, PLAIN2B = 60.0, PLAIN3A = -0.35,
            PLAIN3B = 0.05;
    static final int LOW0 = 4;
    static final double LOW1 = 6.0;
    static final double TROUGH_FALL0 = 0.004, TROUGH_FALL1 = 0.004, FLOOR_FADE = 64.0;
    static final double ICE0 = -0.2, ICE1 = -0.45, MELT0 = -0.1, MELT1 = 0.25, MELT2 = 0.06;
    static final double TROUGH0 = 100.0, TROUGH1 = 4.0, TROUGH2 = 60.0, TROUGH3 = 28.0, TROUGH4 = 80.0;
    static final double WALL0 = 0.35, WALL1 = 80.0;
    static final double FJORD0 = -14.0, FJORD1 = 1400.0, FJORD2 = 30.0, FJORD3 = 150.0;
    static final int NONE = -1; // u32::MAX

    static final int[] NB_OFFSET = {-N - 1, -N, -N + 1, -1, 1, N - 1, N, N + 1};
    static final int[][] NB = {{-1, -1}, {-1, 0}, {-1, 1}, {0, -1}, {0, 1}, {1, -1}, {1, 0}, {1, 1}};

    // ---- the flood ------------------------------------------------------------------------------------------------
    //
    // tile.rs floods with a radix queue over (height, cell) keys: it pops the least key, ties by cell. The flood only
    // pushes keys above the one it just popped (h > lvl + EPS, or lvl + EPS itself), so the keys come out in one
    // ascending run, and any exact priority queue pops the same sequence. Here nearly every push is a cell at its own
    // height (a few hundred of a hundred thousand are raised to lvl + EPS), and those keys are known before the flood
    // starts: the land and border cells are sorted once by (height, cell) (a stable radix sort over cells in index
    // order), and the queue of cells at their own height is a bitset over that rank, popped by the lowest set bit
    // (its lowest is never below the last pop, so a cursor suffices). The raised cells go to a small binary heap
    // over the same keys, and each pop takes the lesser of the two heads. Same keys, same ties, same order as Rust.

    /** A height's key: its bits made to sort as signed longs in the order of the doubles (tile.rs `ordered`). */
    static long floodKey(double v) {
        long bits = Double.doubleToRawLongBits(v);
        return bits ^ ((bits >>> 63) == 0 ? (1L << 63) : -1L) ^ Long.MIN_VALUE;
    }

    static double floodLevel(long key) {
        long o = key ^ Long.MIN_VALUE;
        return Double.longBitsToDouble(o ^ ((o >>> 63) == 0 ? -1L : (1L << 63)));
    }

    /** The flood sort's blocks (each pass counts and scatters by these, in parallel). */
    static final int SORT_BLOCKS = 16;

    static final class Drain {
        final boolean[] land;
        final int[] border;
        // the flood's working arrays, made on the first flood and kept (a Drain is used by one thread at a time)
        private int[] stream; // the land and border cells, by index
        private long[] keys, keys2;
        private int[] cells, cells2, rank;
        private long[] bits, summary;
        private final int[][] blockCounts = new int[SORT_BLOCKS][2048];
        private long[] raisedKey = new long[256];
        private int[] raisedCell = new int[256];

        Drain(boolean[] land, int[] border) {
            this.land = land;
            this.border = border;
        }

        private void prepare() {
            boolean[] in = land.clone();
            for (int c : border) in[c] = true;
            int m = 0;
            for (boolean b : in) if (b) m++;
            stream = new int[m];
            int k = 0;
            for (int c = 0; c < N * N; c++) if (in[c]) stream[k++] = c;
            keys = new long[m];
            keys2 = new long[m];
            cells = new int[m];
            cells2 = new int[m];
            rank = new int[N * N];
            bits = new long[(m + 63) >>> 6];
            summary = new long[(bits.length + 63) >>> 6];
        }

        /**
         * Sorts the stream cells by (key of h, cell): an LSD radix sort over 11-bit digits, stable over cells in index
         * order. Each pass counts and scatters by fixed blocks of the stream, in parallel; the blocks' counts are
         * summed digit by digit, block by block, so the scatter is the same stable order whatever runs where.
         */
        private void sortStream(double[] h) {
            final int m = stream.length;
            final int per = (m + SORT_BLOCKS - 1) / SORT_BLOCKS;
            final long[] a0 = keys;
            final int[] c0 = cells;
            Ops.rows(SORT_BLOCKS, (from, to) -> {
                for (int k = from * per, end = Math.min(to * per, m); k < end; k++) {
                    int c = stream[k];
                    a0[k] = floodKey(h[c]) ^ Long.MIN_VALUE; // unsigned order for the digits
                    c0[k] = c;
                }
            });
            long[] a = keys, b = keys2;
            int[] ac = cells, bc = cells2;
            final int[][] cnt = blockCounts;
            for (int shift = 0; shift < 64; shift += 11) {
                final int sh = shift;
                final long[] fa = a, fb = b;
                final int[] fac = ac, fbc = bc;
                Ops.rows(SORT_BLOCKS, (from, to) -> {
                    for (int blk = from; blk < to; blk++) {
                        int[] cb = cnt[blk];
                        Arrays.fill(cb, 0);
                        for (int k = blk * per, end = Math.min(k + per, m); k < end; k++) cb[(int) (fa[k] >>> sh) & 2047]++;
                    }
                });
                boolean same = false;
                for (int d = 0; d < 2048; d++) {
                    int total = 0;
                    for (int blk = 0; blk < SORT_BLOCKS; blk++) total += cnt[blk][d];
                    if (total != 0) {
                        same = total == m;
                        break;
                    }
                }
                if (same) continue;
                int sum = 0;
                for (int d = 0; d < 2048; d++)
                    for (int blk = 0; blk < SORT_BLOCKS; blk++) {
                        int t = cnt[blk][d];
                        cnt[blk][d] = sum;
                        sum += t;
                    }
                Ops.rows(SORT_BLOCKS, (from, to) -> {
                    for (int blk = from; blk < to; blk++) {
                        int[] cb = cnt[blk];
                        for (int k = blk * per, end = Math.min(k + per, m); k < end; k++) {
                            long v = fa[k];
                            int p = cb[(int) (v >>> sh) & 2047]++;
                            fb[p] = v;
                            fbc[p] = fac[k];
                        }
                    }
                });
                long[] t = a;
                a = b;
                b = t;
                int[] u = ac;
                ac = bc;
                bc = u;
            }
            final long[] fa = a;
            final int[] fac = ac;
            final int[] rk = rank;
            Ops.rows(SORT_BLOCKS, (from, to) -> {
                for (int k = from * per, end = Math.min(to * per, m); k < end; k++) {
                    fa[k] ^= Long.MIN_VALUE;
                    rk[fac[k]] = k;
                }
            });
            keys = a;
            keys2 = b;
            cells = ac;
            cells2 = bc;
        }

        /** The lowest set rank at or after `from` (Integer.MAX_VALUE for none). */
        private int nextSet(int from) {
            long[] bs = bits, sm = summary;
            int w = from >>> 6;
            if (w >= bs.length) return Integer.MAX_VALUE;
            long word = bs[w] & (-1L << from);
            if (word != 0) return (w << 6) + Long.numberOfTrailingZeros(word);
            int next = w + 1;
            int sw = next >>> 6;
            if (sw >= sm.length) return Integer.MAX_VALUE;
            long s = sm[sw] & (-1L << next);
            while (true) {
                if (s != 0) {
                    int ww = (sw << 6) + Long.numberOfTrailingZeros(s);
                    return (ww << 6) + Long.numberOfTrailingZeros(bs[ww]);
                }
                if (++sw >= sm.length) return Integer.MAX_VALUE;
                s = sm[sw];
            }
        }

        /** Returns filled; `order` receives the land cells in the order reached (its count in orderLen[0]). */
        double[] flood(double[] h, int[] order, int[] orderLen) {
            final double EPS = 1e-3;
            if (stream == null) prepare();
            sortStream(h);
            double[] filled = h.clone();
            boolean[] done = new boolean[N * N];
            for (int i = 0; i < N * N; i++) done[i] = !land[i];
            final long[] key = keys;
            final int[] cell = cells, rk = rank;
            final long[] bs = bits, sm = summary;
            Arrays.fill(bs, 0L);
            Arrays.fill(sm, 0L);
            int best = Integer.MAX_VALUE; // the lowest set rank
            for (int c : border) {
                int r = rk[c];
                bs[r >>> 6] |= 1L << r;
                sm[r >>> 12] |= 1L << (r >>> 6);
                if (r < best) best = r;
            }
            long[] hk = raisedKey;
            int[] hc = raisedCell;
            int hs = 0;
            int len = 0;
            while (true) {
                boolean fromStream;
                if (hs > 0) {
                    if (best == Integer.MAX_VALUE) fromStream = false;
                    else {
                        long k = key[best];
                        fromStream = k < hk[0] || (k == hk[0] && cell[best] < hc[0]);
                    }
                } else if (best != Integer.MAX_VALUE) fromStream = true;
                else break;
                int c;
                double lvl;
                if (fromStream) {
                    int r = best;
                    c = cell[r];
                    lvl = h[c];
                    int w = r >>> 6;
                    long word = bs[w] & ~(1L << r);
                    bs[w] = word;
                    if (word == 0) sm[w >>> 6] &= ~(1L << w);
                    best = nextSet(r);
                } else {
                    c = hc[0];
                    lvl = floodLevel(hk[0]);
                    hs--;
                    if (hs > 0) { // sift the last down from the root
                        long lk = hk[hs];
                        int lc = hc[hs];
                        int i = 0;
                        while (true) {
                            int l = 2 * i + 1;
                            if (l >= hs) break;
                            int rr = l + 1;
                            int mm = rr < hs && (hk[rr] < hk[l] || (hk[rr] == hk[l] && hc[rr] < hc[l])) ? rr : l;
                            if (hk[mm] < lk || (hk[mm] == lk && hc[mm] < lc)) {
                                hk[i] = hk[mm];
                                hc[i] = hc[mm];
                                i = mm;
                            } else break;
                        }
                        hk[i] = lk;
                        hc[i] = lc;
                    }
                }
                if (land[c]) order[len++] = c;
                for (int offset : NB_OFFSET) {
                    int i = c + offset;
                    if (!done[i]) {
                        done[i] = true;
                        if (h[i] > lvl + EPS) { // pushed at its own height: its rank in the sorted stream
                            filled[i] = h[i];
                            int r = rk[i];
                            int w = r >>> 6;
                            bs[w] |= 1L << r;
                            sm[w >>> 6] |= 1L << w;
                            if (r < best) best = r;
                        } else { // raised: to the heap
                            double v = lvl + EPS;
                            filled[i] = v;
                            long k = floodKey(v);
                            if (hs == hk.length) {
                                raisedKey = hk = Arrays.copyOf(hk, hs * 2);
                                raisedCell = hc = Arrays.copyOf(hc, hs * 2);
                            }
                            int j = hs++;
                            while (j > 0) {
                                int p = (j - 1) >>> 1;
                                if (k < hk[p] || (k == hk[p] && i < hc[p])) {
                                    hk[j] = hk[p];
                                    hc[j] = hc[p];
                                    j = p;
                                } else break;
                            }
                            hk[j] = k;
                            hc[j] = i;
                        }
                    }
                }
            }
            if (orderLen != null) orderLen[0] = len;
            return filled;
        }

        void receivers(double[] f, int[] rec, double[] dist) {
            double[] nd = new double[8];
            for (int k = 0; k < 8; k++) nd[k] = CELL * Math.sqrt((double) (NB[k][0] * NB[k][0] + NB[k][1] * NB[k][1]));
            Ops.rows(N, (from, to) -> {
                for (int c = from * N; c < to * N; c++) {
                    rec[c] = c;
                    if (dist != null) dist[c] = CELL;
                    if (!land[c]) continue;
                    double best = 0.0;
                    for (int k = 0; k < 8; k++) {
                        int i = c + NB_OFFSET[k];
                        double s = (f[c] - f[i]) / nd[k];
                        if (s > best) {
                            best = s;
                            rec[c] = i;
                            if (dist != null) dist[c] = nd[k];
                        }
                    }
                }
            });
        }
    }

    static double[] accumulate(int[] rec, int[] order, int orderLen, double[] q) {
        for (int k = orderLen - 1; k >= 0; k--) {
            int c = order[k];
            int r = rec[c];
            if (r != c) q[r] += q[c];
        }
        return q;
    }

    static int[] borderOf(boolean[] land) {
        boolean[] d = Ops.dilate(land, N);
        int count = 0;
        for (int c = 0; c < N * N; c++) if (d[c] && !land[c]) count++;
        int[] out = new int[count];
        int k = 0;
        for (int c = 0; c < N * N; c++) if (d[c] && !land[c]) out[k++] = c;
        return out;
    }

    static double plainWide(long seed, double x, double z, double half) {
        double size = smooth(PLAIN1A, PLAIN1B, half);
        if (size > 0.0) return PLAIN0 * size * smooth(PLAIN3A, PLAIN3B, Ops.fbm(seed ^ 0xF100DL, x, z, 1800.0, 2));
        return 0.0;
    }

    static double plainLow(double wide, double level) {
        return wide * (1.0 - smooth(PLAIN2A, PLAIN2B, level));
    }

    static double plainAt(long seed, double x, double z, double level, double half) {
        return plainLow(plainWide(seed, x, z, half), level);
    }

    static double[] minFilter(double[] a, int n, int reach) {
        double[] out = new double[n * n];
        for (int z = 0; z < n; z++)
            for (int x = 0; x < n; x++) {
                int lo = Math.max(x - reach, 0), hi = Math.min(x + reach, n - 1);
                double m = Double.POSITIVE_INFINITY;
                for (int i = lo; i <= hi; i++) m = Math.min(m, a[z * n + i]);
                out[z * n + x] = m;
            }
        return out;
    }

    static double[] minFilterT(double[] a, int n, int reach) {
        double[] t = new double[n * n];
        for (int c = 0; c < n * n; c++) t[c] = a[(c % n) * n + c / n];
        double[] m = minFilter(t, n, reach);
        double[] out = new double[n * n];
        for (int c = 0; c < n * n; c++) out[c] = m[(c % n) * n + c / n];
        return out;
    }

    static float[] glacialTroughs(double[] hh, boolean[] land, Drain drain, double[] seaT, double[] toSea) {
        int n = N;
        int[] order = new int[n * n];
        int[] olen = new int[1];
        double[] filled = drain.flood(hh, order, olen);
        int[] rec = new int[n * n];
        drain.receivers(filled, rec, null);
        double[] q = new double[n * n];
        for (int k = olen[0] - 1; k >= 0; k--) {
            int c = order[k];
            double t = seaT[c] - Math.max(filled[c], 0.0) / Tile.LAPSE;
            double source = smooth(ICE0, ICE1, t) * smooth(20.0, 60.0, filled[c]);
            q[c] = (q[c] + source) * (1.0 - MELT2 * smooth(MELT0, MELT1, t));
            int r = rec[c];
            if (r != c && land[r]) q[r] += q[c];
        }
        double[] floor = new double[n * n];
        Arrays.fill(floor, Double.POSITIVE_INFINITY);
        for (int k = olen[0] - 1; k >= 0; k--) {
            int c = order[k];
            if (q[c] >= TROUGH1) floor[c] = Math.min(floor[c], filled[c] - TROUGH0 * smooth(TROUGH1, TROUGH2, q[c]));
            if (!Double.isFinite(floor[c])) continue;
            double fjord = smooth(FJORD3, 2.0 * FJORD3, q[c]) * (1.0 - smooth(0.5 * FJORD1, FJORD1, toSea[c]));
            double lowest = FJORD2 + (FJORD0 - FJORD2) * fjord + TROUGH_FALL1 * toSea[c];
            floor[c] = Math.max(floor[c], lowest);
            int r = rec[c];
            if (r != c && land[r]) floor[r] = Math.min(floor[r], floor[c] - TROUGH_FALL0 * CELL);
        }
        double[] out = hh.clone();
        double[] cut = out.clone();
        float[] onFloor = new float[n * n];
        for (int c = 0; c < n * n; c++) {
            if (!Double.isFinite(floor[c]) || floor[c] >= filled[c]) continue;
            double half = TROUGH3 + (TROUGH4 - TROUGH3) * smooth(TROUGH1, 4.0 * TROUGH2, q[c]);
            long reach = (long) Math.ceil((half + 160.0) / CELL);
            long i = c / n, j = c % n;
            for (long di = -reach; di <= reach; di++)
                for (long dj = -reach; dj <= reach; dj++) {
                    long a = i + di, b = j + dj;
                    if (a < 0 || b < 0 || a >= n || b >= n) continue;
                    int o = (int) (a * n + b);
                    if (!land[o]) continue;
                    double e = Math.max(CELL * Math.sqrt((double) (di * di + dj * dj)) - half, 0.0);
                    double v = floor[c] + WALL0 * e * e / (e + CELL) + e * e / WALL1;
                    if (v < cut[o]) {
                        cut[o] = v;
                        onFloor[o] = (float) ((1.0 - smooth(0.0, FLOOR_FADE, e)) * smooth(2.0, 10.0, out[o] - v));
                    }
                }
        }
        System.arraycopy(cut, 0, hh, 0, hh.length);
        return onFloor;
    }

    /** A channel's samples: points, levels, and each sample's floodplain in the lowest country. */
    static final class Run {
        double[] px, pz, lev, pl;
        int len;
    }

    private static double cubicPt(double p0, double p1, double p2, double p3, double t) {
        double t2 = t * t, t3 = t * t * t;
        return 0.5 * (2.0 * p1 + (p2 - p0) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3);
    }

    private static double rustSignum(double v) {
        return Double.doubleToRawLongBits(v) < 0 ? -1.0 : 1.0;
    }

    public static Tile generate(long worldSeed, int tx, int tz) {
        final int n = N;
        final long ltx = tx, ltz = tz;
        Ops.Rng rng = new Ops.Rng(Ops.mix(worldSeed, ltx, ltz, 0x5EA1A4DL));

        // ---- the land
        double[] big = noise(rng, 2.5, 4, 0.55);
        double[] mid = noise(rng, 1.2, 3, 0.5);
        double[] fine = noise(rng, 0.4, 2, 0.5);
        double[] isles = noise(rng, 0.22, 2, 0.5);
        double[] raw = new double[n * n];
        double[] edgeIn = new double[n * n];
        double[] fade = new double[n * n];
        double[] inner = new double[n * n];
        int innerLen = 0;
        for (int c = 0; c < n * n; c++) {
            double x = xc(c), z = zc(c);
            edgeIn[c] = Math.min(Math.min(Math.min(x, z), SIZE - x), SIZE - z);
            fade[c] = Ops.clamp((edgeIn[c] - MARGIN) / 1600.0, 0.0, 1.0);
            raw[c] = 0.62 * big[c] + 0.28 * mid[c] + 0.1 * fine[c];
            if (fade[c] >= 1.0) inner[innerLen++] = raw[c];
        }
        double threshold = Ops.percentile(inner, innerLen, 1.0 - LAND);
        boolean[] land = new boolean[n * n];
        for (int c = 0; c < n * n; c++) {
            double potential = raw[c] - threshold - 0.6 * (1.0 - fade[c]);
            land[c] = edgeIn[c] > MARGIN && (potential > 0.0 || (isles[c] > 0.5 && potential > -0.18));
        }
        land = Ops.dilate(Ops.erode(land, n), n);
        for (int c = 0; c < n * n; c++) land[c] &= edgeIn[c] > MARGIN;
        // sounds
        for (int it = 0; it < 24; it++) {
            double[] inland = Ops.distance(land, n);
            int far = 0;
            for (int c = 1; c < n * n; c++) if (Double.compare(inland[c], inland[far]) >= 0) far = c;
            if (inland[far] * CELL <= WIDEST) break;
            double width = rng.uniform(1.6, 2.6);
            int c = far;
            for (int step = 0; step < 4 * n; step++) {
                long i = c / n, j = c % n;
                long r = (long) Math.ceil(width);
                for (long di = -r; di <= r; di++)
                    for (long dj = -r; dj <= r; dj++) {
                        long a = i + di, b = j + dj;
                        if (a >= 0 && b >= 0 && a < n && b < n && (double) (di * di + dj * dj) <= width * width)
                            land[(int) (a * n + b)] = false;
                    }
                if (inland[c] <= 0.0) break;
                double wander = rng.uniform(0.0, 0.9);
                double bestV = Double.POSITIVE_INFINITY;
                int bestC = c;
                for (int[] d : NB) {
                    long a = i + d[0], b = j + d[1];
                    if (a < 0 || b < 0 || a >= n || b >= n) continue;
                    int o = (int) (a * n + b);
                    double v = inland[o] + wander * rng.uniform(0.0, 1.0);
                    if (v < bestV) {
                        bestV = v;
                        bestC = o;
                    }
                }
                c = bestC;
            }
        }
        boolean[] ocean = not(land);
        double[] inlandCells = Ops.distance(land, n);
        double[] offshoreCells = Ops.distance(ocean, n);

        // ---- the rock
        double[] massifs = noise(rng, 2.2, 3, 0.5);
        double strike = rng.uniform(0.0, Math.PI);
        double ks = Math.sin(strike), kc = Math.cos(strike);
        long grainSeed = rng.nextU64();
        double[] ridges = new double[n * n];
        Ops.rows(n, (from, to) -> {
            for (int c = from * n; c < to * n; c++) {
                double x = xc(c), z = zc(c);
                double a = x * kc + z * ks, b = -x * ks + z * kc;
                ridges[c] = Ops.fbm(grainSeed, a / 2.6, b, 520.0, 3);
            }
        });
        double[] troughs = noise(rng, 2.6, 2, 0.5);
        double[] regions = noise(rng, 2.2, 3, 0.5);
        double[] dykes = noise(rng, 1.8, 2, 0.5);
        double[] layered = noise(rng, 3.5, 2, 0.5);
        double[] bedding = noise(rng, 1.5, 2, 0.5);
        double[] u = new double[n * n];
        double[] soft = new double[n * n];
        double[] softSqrt = new double[n * n];
        double[] lay = new double[n * n];
        for (int c = 0; c < n * n; c++) {
            if (land[c]) {
                double inland = inlandCells[c] * CELL;
                double rise = smooth(20.0, 380.0, inland);
                double m = Ops.clamp(0.5 + 0.5 * massifs[c], 0.0, 1.0);
                double mass = m * m;
                double ridge = Math.max(1.0 - 1.6 * Math.abs(ridges[c]), 0.0);
                double tq = troughs[c] / 0.08;
                double trough = Math.exp(-(tq * tq));
                u[c] = (0.03 + 0.97 * rise) * (0.12 + 0.88 * mass) * (0.4 + 0.6 * ridge) * (1.0 - 0.8 * trough);
            }
            double region = Math.pow(2.0, 0.65 * regions[c]);
            double dyke = Math.abs(dykes[c]) < 0.035 ? 0.3 : 1.0;
            soft[c] = region * dyke;
            softSqrt[c] = Math.sqrt(soft[c]);
            lay[c] = Ops.interp(layered[c], new double[] {0.35, 0.55}, new double[] {0.0, 1.0});
        }

        // ---- uplift against river erosion
        Drain drain = new Drain(land.clone(), borderOf(land));
        double[] start = noise(rng, 1.0, 3, 0.5);
        double[] jitter = new double[n * n];
        for (int c = 0; c < n * n; c++) jitter[c] = rng.uniform(-6.0, 6.0);
        double[] h = new double[n * n];
        for (int c = 0; c < n * n; c++)
            h[c] = land[c] ? 0.04 * inlandCells[c] * CELL + 1.5 * (start[c] + 1.0) + jitter[c]
                    : -6.0 - 0.06 * Math.min(offshoreCells[c], 40.0) * CELL;
        double area = CELL * CELL;
        int[] order = new int[n * n];
        int[] olen = new int[1];
        int[] rec = new int[n * n];
        double[] dist = new double[n * n];
        double[] q = new double[n * n];
        // each land cell's erosion factor f and h + uplift: they need only the step's flow, so they are worked out by
        // rows in parallel before the walk down the drainage order, which needs each cell's receiver first; side by
        // side in one array, as the walk visits the cells out of place
        double[] factor = new double[2 * n * n];
        final boolean[] onLand = land;
        for (int step = 0; step < STEPS; step++) {
            double[] filled = drain.flood(h, order, olen);
            drain.receivers(filled, rec, dist);
            Arrays.fill(q, area);
            accumulate(rec, order, olen[0], q);
            final double[] now = h;
            Ops.rows(n, (from, to) -> {
                for (int c = from * n; c < to * n; c++) {
                    if (!onLand[c]) continue;
                    double kk = K_ERODE * soft[c] * bedSoft(lay[c], bedding[c], now[c]);
                    double up = u[c] * UMAX;
                    factor[2 * c] = now[c] + up;
                    factor[2 * c + 1] = kk * Math.pow(q[c], M_EXP) / dist[c];
                }
            });
            double[] hf = h.clone();
            for (int k = 0; k < olen[0]; k++) {
                int c = order[k];
                int r = rec[c];
                double base = filled[r] > hf[r] ? filled[r] : hf[r];
                double f = factor[2 * c + 1];
                hf[c] = (factor[2 * c] + f * base) / (1.0 + f); // (h + up + f * base) / (1 + f)
            }
            double[] next = h.clone();
            final boolean[] fl = land;
            Ops.rows(n, (from, to) -> {
                for (int c = from * n; c < to * n; c++) {
                    if (!fl[c]) continue;
                    double z0 = Math.min(hf[c], 0.0);
                    double lap = (fl[c - n] ? hf[c - n] : z0) + (fl[c + n] ? hf[c + n] : z0) + (fl[c - 1] ? hf[c - 1] : z0)
                            + (fl[c + 1] ? hf[c + 1] : z0) - 4.0 * hf[c];
                    next[c] = hf[c] + D_HILL * softSqrt[c] * lap;
                }
            });
            h = next;
        }

        // ---- the final heights
        double[] heights = new double[n * n];
        int hl = 0;
        for (int c = 0; c < n * n; c++) if (land[c]) heights[hl++] = h[c];
        double drown = Ops.percentile(heights, hl, DROWN);
        double top = Math.max(Ops.percentile(heights, hl, 0.999), drown + 1e-6);
        double peak = PEAK * rng.uniform(0.95, 1.03);
        double[] hh = new double[n * n];
        for (int c = 0; c < n * n; c++) hh[c] = land[c] ? (h[c] - drown) / (top - drown) * peak : h[c];
        final double x0 = tx * SIZE - SIZE / 2.0, z0 = tz * SIZE - SIZE / 2.0;
        float[] trough;
        {
            double[] inland = new double[n * n];
            for (int c = 0; c < n * n; c++) inland[c] = inlandCells[c] * CELL;
            double[] seaT = new double[n * n];
            final double[] inl = inland;
            Ops.rows(n, (from, to) -> {
                for (int c = from * n; c < to * n; c++) {
                    double x = x0 + xc(c), z = z0 + zc(c);
                    double mild = 1.0 - Tile.COAST_MILD * (1.0 - smooth(0.0, Tile.COAST_REACH, inl[c]));
                    seaT[c] = Tile.latitude(z) * mild + Tile.WARM_FOOT
                            + Tile.REGION * Ops.fbm(worldSeed ^ 0xC11AL, x, z, Tile.REGION_PERIOD, 2);
                }
            });
            trough = glacialTroughs(hh, land, drain, seaT, inland);
        }
        boolean[] land2 = new boolean[n * n];
        for (int c = 0; c < n * n; c++) land2[c] = land[c] && hh[c] > 0.0;
        boolean[] ocean2 = not(land2);
        double[] seaCells = Ops.distance(land2, n);
        double[] shoreCells = Ops.distance(ocean2, n);
        for (int c = 0; c < n * n; c++) {
            if (!land2[c]) {
                double shelf = -2.0 - 22.0 * (1.0 - Math.exp(-shoreCells[c] * CELL / 260.0));
                hh[c] = Math.min(0.5 * hh[c] + 0.5 * shelf, -1.0);
            }
        }
        double[] seaTemp = new double[n * n];
        Ops.rows(n, (from, to) -> {
            for (int c = from * n; c < to * n; c++) {
                double x = x0 + xc(c), z = z0 + zc(c);
                double mild = 1.0 - Tile.COAST_MILD * (1.0 - smooth(0.0, Tile.COAST_REACH, seaCells[c] * CELL));
                seaTemp[c] = Tile.latitude(z) * mild + Tile.WARM_FOOT
                        + Tile.REGION * Ops.fbm(worldSeed ^ 0xC11AL, x, z, Tile.REGION_PERIOD, 2);
            }
        });
        for (int c = 0; c < n * n; c++) {
            if (land2[c] && hh[c] < STRANDFLAT1) {
                double cold = smooth(COLD0, COLD1, seaTemp[c]);
                if (cold > 0.0) {
                    double hv = hh[c], k = STRANDFLAT1, r = 1.0 - STRANDFLAT0 * cold;
                    hh[c] = hv * r + (1.0 - r) * hv * hv * hv / (k * k);
                }
            }
        }
        Drain drain2 = new Drain(land2.clone(), borderOf(land2));
        double[] filled2 = drain2.flood(hh, order, olen);
        final int orderLen = olen[0];
        for (int k = 0; k < orderLen; k++) hh[order[k]] = filled2[order[k]];
        drain2.receivers(hh, rec, null);
        double[] cells = new double[n * n];
        Arrays.fill(cells, 1.0);
        accumulate(rec, order, orderLen, cells);
        Tile t = new Tile();
        t.height = new float[n * n];
        t.toSea = new float[n * n];
        for (int c = 0; c < n * n; c++) {
            t.height[c] = (float) hh[c];
            t.toSea[c] = (float) (seaCells[c] * CELL);
        }

        // ---- climate
        double[] warmNoise = noise(rng, 3.0, 3, 0.5);
        double[] rainNoise = noise(rng, 2.5, 3, 0.5);
        t.temperature = new float[n * n];
        for (int c = 0; c < n * n; c++) {
            double tt = seaTemp[c] + 0.06 * warmNoise[c] - Math.max(hh[c], 0.0) / Tile.LAPSE;
            t.temperature[c] = (float) Ops.clamp(tt, -1.0, 1.0);
        }
        double[] hp = new double[n * n];
        for (int c = 0; c < n * n; c++) hp[c] = Math.max(hh[c], 0.0);
        double[] hs = Ops.gaussian(hp, n, 7.0);
        // the plains
        {
            final double NONEH = 1e6;
            double[] ground = new double[n * n];
            for (int c = 0; c < n * n; c++) ground[c] = land2[c] ? Math.max(hh[c], 0.0) : NONEH;
            double[] lowest = minFilter(minFilterT(ground, n, LOW0), n, LOW0);
            for (int c = 0; c < n * n; c++) if (lowest[c] >= NONEH) lowest[c] = 0.0;
            double[] low = Ops.gaussian(lowest, n, LOW1);
            double[] e = hh.clone();
            double[] calm = new double[n * n];
            for (int c = 0; c < n * n; c++) {
                if (!land2[c]) continue;
                double plain = World.plains(worldSeed, x0 + xc(c), z0 + zc(c), hs[c], seaCells[c] * CELL);
                if (plain > 0.0) {
                    double level = low[c] + World.PLAINS6 * (hs[c] - low[c]);
                    double levelled = level + (hh[c] - level) * (1.0 - World.PLAINS1 * plain);
                    double standing = hh[c] - World.PLAINS_DROP * plain;
                    e[c] = Math.min(hh[c], Math.max(levelled, standing));
                    calm[c] = plain * smooth(-6.0, 0.0, levelled - standing);
                }
            }
            double[] guard = new double[n * n];
            for (int c = 0; c < n * n; c++)
                guard[c] = land2[c] && (float) cells[c] >= Tile.STREAM_CELLS ? hh[c] - 1.0 : Double.NEGATIVE_INFINITY;
            double stp = World.PLAINS_FAN * CELL, diag = World.PLAINS_FAN * CELL * Math.sqrt(2.0);
            for (int pass = 0; pass < 2; pass++) {
                int s = pass == 0 ? -1 : 1;
                int[][] nbs = {{s, -1}, {s, 0}, {s, 1}, {0, s}};
                double[] costs = {diag, stp, diag, stp};
                for (int it = 0; it < n * n; it++) {
                    int c = pass == 0 ? it : n * n - 1 - it;
                    int i = c / n, j = c % n;
                    for (int k = 0; k < 4; k++) {
                        int a = i + nbs[k][0], b = j + nbs[k][1];
                        if (a >= 0 && b >= 0 && a < n && b < n) guard[c] = Math.max(guard[c], guard[a * n + b] - costs[k]);
                    }
                }
            }
            for (int c = 0; c < n * n; c++) e[c] = Math.max(e[c], Math.min(guard[c], hh[c]));
            double[] calmS = Ops.gaussian(calm, n, 1.0);
            double[] ef = drain2.flood(e, new int[n * n], null);
            t.eased = new float[n * n];
            t.calm = new float[n * n];
            for (int c = 0; c < n * n; c++) {
                t.eased[c] = (float) ef[c];
                t.calm[c] = (float) calmS[c];
            }
        }
        double[] rain;
        {
            double[] m = new double[n];
            Arrays.fill(m, 1.0);
            double[] rn = new double[n * n];
            double[] prev = new double[n];
            for (int z = 0; z < n; z++) prev[z] = hs[z * n];
            double refill = 1.0 - Math.exp(-KM / 0.8);
            for (int x = 0; x < n; x++) {
                for (int z = 0; z < n; z++) {
                    int c = z * n + x;
                    double rise = Math.max(hs[c] - prev[z], 0.0);
                    double rate = land2[c] ? Math.min(0.012 + 0.012 * rise, 0.3) : 0.004;
                    double p = m[z] * rate;
                    rn[c] = p;
                    m[z] -= 0.7 * p;
                    if (!land2[c]) m[z] += refill * smooth(2.0, 10.0, shoreCells[c]) * (1.0 - m[z]);
                    m[z] = Ops.clamp(m[z], 0.0, 1.0);
                    prev[z] = hs[c];
                }
                m = Ops.gaussianLine(m, 4.0);
            }
            rain = Ops.gaussian(rn, n, 4.0);
            for (int c = 0; c < n * n; c++) rain[c] *= 1.0 + 0.4 * rainNoise[c];
        }
        rain = Ops.gaussian(rain, n, 10.0);
        int[] byRain = sortedLand(land2, rain);
        double[] rank = new double[n * n];
        Arrays.fill(rank, -1.0);
        int cnt = Math.max(byRain.length, 2);
        for (int k = 0; k < byRain.length; k++) rank[byRain[k]] = (double) k / (double) (cnt - 1);
        t.humidity = new float[n * n];
        double[] hx = {0.0, 0.2, 0.4, 0.6, 0.8, 1.0}, hy = {-1.0, -0.35, -0.1, 0.1, 0.3, 1.0};
        for (int c = 0; c < n * n; c++) t.humidity[c] = rank[c] >= 0.0 ? (float) Ops.interp(rank[c], hx, hy) : 0f;
        Climate.spreadToSea(t.humidity, land2, n, 12);
        t.continentalness = new float[n * n];
        double[] lx = {0.0, 60.0, 260.0, 650.0, 1300.0}, ly = {-0.17, -0.1, 0.04, 0.32, 0.6};
        double[] sx = {0.0, 200.0, 800.0, 2000.0}, sy = {-0.2, -0.3, -0.5, -0.8};
        for (int c = 0; c < n * n; c++)
            t.continentalness[c] = land2[c] ? (float) Ops.interp(seaCells[c] * CELL, lx, ly)
                    : (float) Ops.interp(shoreCells[c] * CELL, sx, sy);
        double[][] g = Ops.gradient(Ops.boxMean(hp, n, 5), n, CELL);
        double[] enoise = noise(rng, 1.5, 3, 0.5);
        t.erosion = new float[n * n];
        for (int c = 0; c < n * n; c++) {
            double steep = Ops.hypot(g[0][c], g[1][c]);
            t.erosion[c] = (float) Ops.clamp(
                    0.45 - 1.4 * Ops.clamp(hh[c] / 190.0, 0.0, 1.0) - 1.2 * steep + 0.4 * enoise[c], -1.0, 1.0);
        }
        double[] w1 = noise(rng, 1.6, 3, 0.5);
        t.weirdness = new float[n * n];
        for (int c = 0; c < n * n; c++) {
            double v = Ops.clamp(w1[c], -1.0, 1.0);
            t.weirdness[c] = (float) (rustSignum(v) * Math.max(Math.abs(v), 0.06));
        }
        t.trough = trough;

        // ---- the watershed
        int[] basin = new int[n * n];
        for (int c = 0; c < n * n; c++) basin[c] = c;
        for (int k = 0; k < orderLen; k++) {
            int c = order[k];
            int r = rec[c];
            basin[c] = (r == c || !land2[r]) ? c : basin[r];
        }
        t.basin = basin;
        t.receivers = rec.clone();
        t.area = new float[n * n];
        for (int c = 0; c < n * n; c++) t.area[c] = (float) cells[c];

        channels(t, worldSeed, tx, tz, land2, order, orderLen, rec, cells);
        return t;
    }

    private static double bedSoft(double lay, double bedding, double h) {
        if (lay <= 0.0 || h < 6.0) return 1.0;
        double phase = Ops.remEuclid(h / 34.0 + 0.6 * bedding, 1.0);
        return phase < 0.28 ? 1.0 - 0.8 * lay : 1.0;
    }

    private static double[] noise(Ops.Rng rng, double period, int oct, double gain) {
        return Ops.smoothNoise(rng, N, WORLD_KM, period, oct, gain);
    }

    static double xc(int c) {
        return ((c % N) + 0.5) * CELL;
    }

    static double zc(int c) {
        return ((c / N) + 0.5) * CELL;
    }

    private static boolean[] not(boolean[] a) {
        boolean[] o = new boolean[a.length];
        for (int i = 0; i < a.length; i++) o[i] = !a[i];
        return o;
    }

    /** Land cells sorted by (rain, index) ascending: rain by total order, then index. */
    private static int[] sortedLand(boolean[] land, double[] rain) {
        int count = 0;
        for (boolean l : land) if (l) count++;
        long[] keys = new long[count];
        int[] idx = new int[count];
        int k = 0;
        for (int c = 0; c < land.length; c++) if (land[c]) idx[k++] = c;
        // sort indices by (rain, index) with a merge sort on primitive arrays
        int[] tmp = new int[count];
        mergeSort(idx, tmp, 0, count, rain);
        return idx;
    }

    private static boolean less(int a, int b, double[] key) {
        int cmp = Double.compare(key[a], key[b]);
        return cmp < 0 || (cmp == 0 && a < b);
    }

    private static void mergeSort(int[] a, int[] tmp, int lo, int hi, double[] key) {
        if (hi - lo < 2) return;
        int mid = (lo + hi) >>> 1;
        mergeSort(a, tmp, lo, mid, key);
        mergeSort(a, tmp, mid, hi, key);
        int i = lo, j = mid, k = lo;
        while (i < mid && j < hi) tmp[k++] = less(a[j], a[i], key) ? a[j++] : a[i++];
        while (i < mid) tmp[k++] = a[i++];
        while (j < hi) tmp[k++] = a[j++];
        System.arraycopy(tmp, lo, a, lo, hi - lo);
    }

    // ---- the channels ----------------------------------------------------------------------------------------------

    private static void channels(Tile t, long worldSeed, int tx, int tz, boolean[] land, int[] order, int orderLen,
            int[] rec, double[] cells) {
        final int n = N;
        final long ltx = tx, ltz = tz;
        boolean[] chan = new boolean[n * n];
        for (int c = 0; c < n * n; c++) chan[c] = land[c] && (float) cells[c] >= Tile.STREAM_CELLS;
        int[] up = new int[n * n];
        Arrays.fill(up, NONE);
        int[] orderS = new int[n * n];
        int[] inflowM = new int[n * n], inflowK = new int[n * n];
        for (int k = orderLen - 1; k >= 0; k--) {
            int c = order[k];
            if (!chan[c]) continue;
            int m = inflowM[c], kk = inflowK[c];
            int o = m == 0 ? 1 : kk >= 2 ? Math.min(m + 1, 255) : m;
            orderS[c] = o;
            int r = rec[c];
            if (r != c && chan[r]) {
                if (o > inflowM[r]) {
                    inflowM[r] = o;
                    inflowK[r] = 1;
                } else if (o == inflowM[r]) {
                    inflowK[r] = Math.min(inflowK[r] + 1, 255);
                }
                if (up[r] == NONE || cells[c] > cells[up[r]]) up[r] = c;
            }
        }
        float[] height = t.height;
        Run[] runs = new Run[n * n];
        double[] arrive = new double[n * n];
        Arrays.fill(arrive, Double.POSITIVE_INFINITY);
        int[] channelCells = new int[n * n];
        int cc = 0;
        for (int k = orderLen - 1; k >= 0; k--) if (chan[order[k]]) channelCells[cc++] = order[k];
        // each run's samples and the floor under each (by rows: a run needs only the map), then the levels in order
        // down the drainage, each run starting from the lowest level arriving from upstream
        Ops.rows(cc, (from, to) -> {
            double[] pt = new double[2];
            for (int k = from; k < to; k++) buildRun(channelCells[k], t, worldSeed, tx, tz, land, rec, cells, chan, up, runs, pt);
        });
        for (int k = 0; k < cc; k++) {
            int c = channelCells[k];
            Run run = runs[c];
            double level = arrive[c];
            for (int i = 0; i < run.len; i++) {
                level = Math.min(level, run.lev[i]);
                run.lev[i] = level;
            }
            int r = rec[c];
            if (chan[r]) arrive[r] = Math.min(arrive[r], level);
        }
        final int channelCount = cc;

        // the grid of samples
        final double g = 16.0;
        final int reachKeys = (int) Math.ceil(Tile.REACH / g);
        final int span = (int) Math.ceil((SIZE + 2.0 * (MOUTH_RUN + Tile.REACH + g)) / g);
        int[] start = new int[span * span + 1];
        for (int k = 0; k < channelCount; k++) {
            Run run = runs[channelCells[k]];
            for (int i = 0; i < run.len; i++) start[key(run.px[i], span, g) + span * key(run.pz[i], span, g) + 1]++;
        }
        for (int i = 0; i < span * span; i++) start[i + 1] += start[i];
        int[] fill = start.clone();
        int total = start[span * span];
        int[] entC = new int[total], entI = new int[total];
        for (int k = 0; k < channelCount; k++) {
            int c = channelCells[k];
            Run run = runs[c];
            for (int i = 0; i < run.len; i++) {
                int s = key(run.px[i], span, g) + span * key(run.pz[i], span, g);
                entC[fill[s]] = c;
                entI[fill[s]] = i;
                fill[s]++;
            }
        }
        // each channel cell's next RELATED cells downstream (by its index in channelCells)
        int[] slotOf = new int[n * n];
        Arrays.fill(slotOf, -1);
        for (int k = 0; k < channelCount; k++) slotOf[channelCells[k]] = k;
        int[] downs = new int[channelCount * RELATED];
        Arrays.fill(downs, NONE);
        for (int k = 0; k < channelCount; k++) {
            int at = channelCells[k];
            for (int s = 0; s < RELATED; s++) {
                int r = rec[at];
                if (r == at || !chan[r]) break;
                downs[k * RELATED + s] = r;
                at = r;
            }
        }
        // each channel cell's half width (a log apiece, so worked out once for the searches)
        double[] halfOf = new double[n * n];
        for (int k = 0; k < channelCount; k++) halfOf[channelCells[k]] = halfAt(cells, channelCells[k]);
        boolean[] active = new boolean[span * span];
        boolean[] spare = new boolean[span * span];
        boolean activeAll = true;
        double[][] before = new double[channelCount][];
        for (int k = 0; k < channelCount; k++) before[k] = new double[runs[channelCells[k]].len];
        double[][] foundV = new double[channelCount][];
        double[] arr = new double[n * n];
        // the samples each channel's junction reaches (fixed: they hang on the geometry alone), flat by channel
        int[] joinFirst = new int[channelCount + 1];
        int joins = 0;
        for (int k = 0; k < channelCount; k++) joins += runs[channelCells[k]].len;
        int[] joinAt = new int[joins];
        joins = 0;
        for (int k = 0; k < channelCount; k++) {
            int c = channelCells[k];
            int r = rec[c];
            double reach = chan[r] ? halfAt(cells, r) + halfAt(cells, c) + JOIN : 0.0;
            Run run = runs[c];
            double ex = run.px[run.len - 1], ez = run.pz[run.len - 1];
            joinFirst[k] = joins;
            for (int i = 0; i < run.len; i++)
                if (Ops.hypot(run.px[i] - ex, run.pz[i] - ez) <= reach || i + 1 == run.len) joinAt[joins++] = i;
        }
        joinFirst[channelCount] = joins;
        for (int pass = 0; pass < 200; pass++) {
            Ops.rows(channelCount, (from, to) -> {
                for (int k = from; k < to; k++) {
                    double[] lev = runs[channelCells[k]].lev;
                    System.arraycopy(lev, 0, before[k], 0, lev.length);
                }
            });
            if (pass > 0) {
                final boolean all = activeAll;
                final boolean[] act = active;
                // the channels dealt out in turn (o = b, b + DEAL, ...), so the strips share the active ones evenly
                Ops.rows(DEAL, (from, to) -> {
                    for (int b = from; b < to; b++) for (int o = b; o < channelCount; o += DEAL) {
                        int c = channelCells[o];
                        Run run = runs[c];
                        double hc = halfOf[c];
                        double[] found = null;
                        for (int i = 0; i < run.len; i++) {
                            double px = run.px[i], pz = run.pz[i];
                            int kx = key(px, span, g), kz = key(pz, span, g);
                            if (!all && !act[kz * span + kx]) continue;
                            double best = run.lev[i];
                            for (int qz = Math.max(kz - reachKeys, 0); qz <= Math.min(kz + reachKeys, span - 1); qz++)
                                for (int qx = Math.max(kx - reachKeys, 0); qx <= Math.min(kx + reachKeys, span - 1); qx++) {
                                    int sl = qz * span + qx;
                                    for (int e = start[sl]; e < start[sl + 1]; e++) {
                                        int c2 = entC[e];
                                        if (c2 == c) continue;
                                        Run other = runs[c2];
                                        int j = entI[e];
                                        double lq = other.lev[j];
                                        if (lq >= best) continue;
                                        double d = Ops.hypot(px - other.px[j], pz - other.pz[j]);
                                        if (d > Tile.REACH) continue;
                                        double side = related(downs, slotOf[c], slotOf[c2], c, c2) ? SIDE0 : SIDE1;
                                        double pl = plainLow(other.pl[j], lq);
                                        double upv = Tile.riseOver(Math.max(d - hc - side, 0.0), halfOf[c2], pl);
                                        best = Math.min(best, lq + (upv < 1.0 ? 0.0 : upv));
                                    }
                                }
                            if (best < run.lev[i]) {
                                if (found == null) {
                                    found = new double[run.len];
                                    Arrays.fill(found, Double.NaN);
                                }
                                found[i] = best;
                            }
                        }
                        foundV[o] = found;
                    }
                });
                boolean any = false;
                for (int o = 0; o < channelCount && !any; o++) any = foundV[o] != null;
                if (!any) break; // (a found array holds at least one level)
                Ops.rows(channelCount, (from, to) -> {
                    for (int o = from; o < to; o++) {
                        double[] f = foundV[o];
                        if (f == null) continue;
                        double[] lev = runs[channelCells[o]].lev;
                        for (int i = 0; i < f.length; i++)
                            if (!Double.isNaN(f[i])) lev[i] = Math.min(lev[i], f[i]);
                        foundV[o] = null;
                    }
                });
                Arrays.fill(arr, Double.POSITIVE_INFINITY);
                for (int k = 0; k < channelCount; k++) {
                    int c = channelCells[k];
                    Run run = runs[c];
                    double level = arr[c];
                    for (int i = 0; i < run.len; i++) {
                        level = Math.min(level, run.lev[i]);
                        run.lev[i] = level;
                    }
                    int r = rec[c];
                    if (chan[r]) arr[r] = Math.min(arr[r], level);
                }
            }
            for (int k = 0; k < channelCount; k++) {
                int c = channelCells[k];
                int r = rec[c];
                double j = chan[r] ? runs[r].lev[0] : 0.0;
                double[] lev = runs[c].lev;
                for (int e = joinFirst[k]; e < joinFirst[k + 1]; e++) {
                    int i = joinAt[e];
                    lev[i] = Math.min(lev[i], j);
                }
            }
            boolean[] next = spare;
            Arrays.fill(next, false);
            java.util.concurrent.atomic.AtomicBoolean changed = new java.util.concurrent.atomic.AtomicBoolean();
            Ops.rows(channelCount, (from, to) -> { // (marks only set flags, so the strips' order doesn't matter)
                boolean mine = false;
                for (int k = from; k < to; k++) {
                    Run run = runs[channelCells[k]];
                    double[] was = before[k];
                    for (int i = 0; i < run.len; i++) {
                        if (run.lev[i] < was[i]) {
                            mine = true;
                            int kx = key(run.px[i], span, g), kz = key(run.pz[i], span, g);
                            for (int dz = -reachKeys; dz <= reachKeys; dz++)
                                for (int dx = -reachKeys; dx <= reachKeys; dx++) {
                                    int ax = kx + dx, az = kz + dz;
                                    if (ax >= 0 && az >= 0 && ax < span && az < span) next[az * span + ax] = true;
                                }
                        }
                    }
                }
                if (mine) changed.set(true);
            });
            boolean anyNext = changed.get();
            if (pass > 0 && !anyNext) break;
            activeAll = pass == 0;
            spare = active;
            active = next;
        }
        // stepped cascades (over every cell with a run, in cell order)
        for (int c = 0; c < n * n; c++) {
            Run run = runs[c];
            if (run == null) continue;
            for (int j = 3; j < run.len; j++) {
                double top = Math.floor(run.lev[j - 1]), foot = Math.floor(run.lev[j]);
                double d = top - foot;
                if (d >= CASCADE0 && (Ops.mix(worldSeed, ltx, ltz, c, j, 0xCA5CL) & 1L) == 0) {
                    run.lev[j - 1] = Math.min(run.lev[j - 1], top - Ops.round(d * 2.0 / 3.0));
                    run.lev[j - 2] = Math.min(run.lev[j - 2], top - Ops.round(d / 3.0));
                }
            }
        }
        // hanging mouths
        for (int k = 0; k < channelCount; k++) {
            int c = channelCells[k];
            if (chan[rec[c]] || halfAt(cells, c) > HANG0) continue;
            Run run = runs[c];
            int e = -1;
            for (int i = run.len - 1; i >= 0; i--) {
                if (hsAt(height, run.px[i], run.pz[i]) > 0.0) {
                    e = i;
                    break;
                }
            }
            if (e < 0 || e + 1 >= run.len) continue;
            if (Ops.fbm(worldSeed ^ 0xC058L, run.px[e] + tx * SIZE, run.pz[e] + tz * SIZE, 2000.0, 2) < HANG1) continue;
            int b = e;
            double back = 0.0;
            while (b > 0 && back < HANG2) {
                back += Ops.hypot(run.px[b] - run.px[b - 1], run.pz[b] - run.pz[b - 1]);
                b--;
            }
            double held = run.lev[b];
            if (held < HANG3 || held > HANG_HIGH || back < HANG2) continue;
            for (int i = b; i <= e; i++) run.lev[i] = held;
        }
        // the pieces
        float[] pieces = new float[1 << 16];
        int pc = 0;
        int[] rawFirst = new int[channelCount], rawLast = new int[channelCount], rawCell = new int[channelCount];
        int[] linkOf = new int[n * n];
        Arrays.fill(linkOf, NONE);
        float[] falls = new float[1024];
        int fc = 0;
        for (int kc = 0; kc < channelCount; kc++) {
            int c = channelCells[kc];
            Run run = runs[c];
            float half = (float) halfAt(cells, c);
            float depth = Tile.depthOf(half);
            int first = pc;
            int k = run.len - 1;
            double[] toEnd = new double[k + 1];
            for (int i = k - 1; i >= 0; i--)
                toEnd[i] = toEnd[i + 1] + Ops.hypot(run.px[i + 1] - run.px[i], run.pz[i + 1] - run.pz[i]);
            boolean mouth = !chan[rec[c]];
            int pool = 0;
            float poolDepth = 0f, poolWide = 1f;
            double fallTop = Double.NEGATIVE_INFINITY, since = Double.POSITIVE_INFINITY;
            for (int i = 0; i < k; i++) {
                double level = levelAt(run, i);
                double before2;
                if (i > 0) before2 = levelAt(run, i - 1);
                else if (up[c] != NONE) {
                    Run uu = runs[up[c]];
                    before2 = levelAt(uu, uu.len - 2);
                } else before2 = level;
                double wallTop = level;
                double back = 0.0;
                Run rr = run;
                int j = i, ccell = c;
                while (true) {
                    if (j == 0) {
                        if (up[ccell] == NONE) break;
                        ccell = up[ccell];
                        rr = runs[ccell];
                        j = rr.len - 1;
                    }
                    back += Ops.hypot(rr.px[j] - rr.px[j - 1], rr.pz[j] - rr.pz[j - 1]);
                    j--;
                    wallTop = Math.max(wallTop, levelAt(rr, j));
                    if (back > Tile.REACH) break;
                }
                double ax = run.px[i], az = run.pz[i], bx = run.px[i + 1], bz = run.pz[i + 1];
                float step = (float) Math.max(before2 - level, 0.0);
                if (step >= Tile.FALL) {
                    if (fc + 4 > falls.length) falls = Arrays.copyOf(falls, falls.length * 2);
                    falls[fc++] = (float) ax;
                    falls[fc++] = (float) az;
                    falls[fc++] = (float) (63.0 + before2);
                    falls[fc++] = step;
                    pool = step >= 8.0f ? 4 : 3;
                    poolDepth = Math.round(Math.max(1.0f, Math.min(3.0f, 0.3f * step)));
                    poolWide = step >= 8.0f ? Math.round(Math.max(1.0f, Math.min(3.0f, step / CASCADE1))) : 1.0f;
                }
                float hw = half, dp = depth;
                if (pool > 0) {
                    pool--;
                    hw += poolWide;
                    dp += poolDepth;
                } else if (2.0f * half >= 4.0f
                        && Long.remainderUnsigned(Ops.mix(worldSeed, ltx, ltz, c, i, 0x9001L), 11) == 0) {
                    dp += 1.0f;
                }
                if (mouth) {
                    double tt = 1.0 - smooth(0.0, 24.0 + 6.0 * half, toEnd[i + 1]);
                    hw += Math.max(Math.min(1.0f + 1.5f * half, 8.0f) * (float) tt, 0.0f);
                }
                if ((double) step >= (double) Tile.NOTCH0) {
                    fallTop = before2;
                    since = 0.0;
                }
                boolean notched = since == 0.0;
                double plain = 0.0;
                if (!mouth) {
                    double mx = 0.5 * (ax + bx) + tx * SIZE, mz = 0.5 * (az + bz) + tz * SIZE;
                    plain = plainAt(worldSeed, mx, mz, level, half);
                }
                if (pc + Tile.PS > pieces.length) pieces = Arrays.copyOf(pieces, pieces.length * 2);
                pieces[pc + Tile.AX] = (float) ax;
                pieces[pc + Tile.AZ] = (float) az;
                pieces[pc + Tile.BX] = (float) bx;
                pieces[pc + Tile.BZ] = (float) bz;
                pieces[pc + Tile.LEVEL] = (float) (63.0 + level);
                pieces[pc + Tile.HALF] = hw;
                pieces[pc + Tile.DEPTH] = dp;
                pieces[pc + Tile.STEP] = step;
                pieces[pc + Tile.WALL] = (float) (wallTop - level);
                pieces[pc + Tile.NOTCH] = notched ? (float) (fallTop - level) : 0f;
                pieces[pc + Tile.BACK] = notched ? (float) since : Float.POSITIVE_INFINITY;
                pieces[pc + Tile.PLAIN] = (float) plain;
                pc += Tile.PS;
                since += Ops.hypot(bx - ax, bz - az);
            }
            linkOf[c] = kc;
            rawFirst[kc] = first / Tile.PS;
            rawLast[kc] = pc / Tile.PS;
            rawCell[kc] = c;
        }
        t.pieces = Arrays.copyOf(pieces, pc);
        t.pieceCount = pc / Tile.PS;
        t.falls = Arrays.copyOf(falls, fc);
        // the links, and which may reach each cell
        int[] listCount = new int[n * n];
        int[] li = new int[channelCount * Tile.LI];
        float[] lf = new float[channelCount * Tile.LF];
        int[] boxes = new int[channelCount * 4];
        float reach = (float) Tile.REACH;
        for (int k = 0; k < channelCount; k++) {
            int first = rawFirst[k], last = rawLast[k], c = rawCell[k];
            float lo0 = Float.MAX_VALUE, lo1 = Float.MAX_VALUE, hi0 = -Float.MAX_VALUE, hi1 = -Float.MAX_VALUE;
            float run = 0f;
            for (int p = first; p < last; p++) {
                int o = p * Tile.PS;
                float ax = t.pieces[o + Tile.AX], az = t.pieces[o + Tile.AZ], bx = t.pieces[o + Tile.BX],
                        bz = t.pieces[o + Tile.BZ];
                lo0 = Math.min(lo0, Math.min(ax, bx));
                lo1 = Math.min(lo1, Math.min(az, bz));
                hi0 = Math.max(hi0, Math.max(ax, bx));
                hi1 = Math.max(hi1, Math.max(az, bz));
                float dx = bx - ax, dz = bz - az;
                run += (float) Math.sqrt((double) dx * dx + (double) dz * dz);
            }
            lo0 -= reach;
            lo1 -= reach;
            hi0 += reach;
            hi1 += reach;
            run = Math.max(run, 1.0f);
            int i0 = (int) Math.max(cellOf(lo1), 0), i1 = (int) Math.min(cellOf(hi1), n - 1);
            int j0 = (int) Math.max(cellOf(lo0), 0), j1 = (int) Math.min(cellOf(hi0), n - 1);
            boxes[k * 4] = i0;
            boxes[k * 4 + 1] = i1;
            boxes[k * 4 + 2] = j0;
            boxes[k * 4 + 3] = j1;
            for (int i = i0; i <= i1; i++)
                for (int j = j0; j <= j1; j++) listCount[i * n + j]++;
            int r = rec[c];
            double drop = (double) (t.pieces[first * Tile.PS + Tile.LEVEL] - t.pieces[(last - 1) * Tile.PS + Tile.LEVEL]);
            double aKm = cells[c] * CELL * CELL / 1e6;
            li[k * Tile.LI] = first;
            li[k * Tile.LI + 1] = last;
            li[k * Tile.LI + 2] = c;
            li[k * Tile.LI + 3] = chan[r] ? linkOf[r] : NONE;
            li[k * Tile.LI + 4] = orderS[c];
            lf[k * Tile.LF] = lo0;
            lf[k * Tile.LF + 1] = lo1;
            lf[k * Tile.LF + 2] = hi0;
            lf[k * Tile.LF + 3] = hi1;
            lf[k * Tile.LF + 4] = (float) aKm;
            lf[k * Tile.LF + 5] = (float) Math.min(
                    0.4 + 0.25 * Math.log10(Math.max(aKm * 100.0, 1.0)) + 3.0 * Math.sqrt(drop / (double) run), 3.0);
        }
        int[] st = new int[n * n + 1];
        for (int c = 0; c < n * n; c++) st[c + 1] = st[c] + listCount[c];
        int[] index = new int[st[n * n]];
        int[] pos = Arrays.copyOf(st, n * n);
        for (int k = 0; k < channelCount; k++) {
            for (int i = boxes[k * 4]; i <= boxes[k * 4 + 1]; i++)
                for (int j = boxes[k * 4 + 2]; j <= boxes[k * 4 + 3]; j++) index[pos[i * n + j]++] = k;
        }
        t.linkInts = li;
        t.linkFloats = lf;
        t.linkCount = channelCount;
        t.linkOf = linkOf;
        t.start = st;
        t.index = index;
    }

    /** One channel cell's run: its samples, the floor under each (lev, before the running minimum), its plains. */
    private static void buildRun(int c, Tile t, long worldSeed, int tx, int tz, boolean[] land, int[] rec,
            double[] cells, boolean[] chan, int[] up, Run[] runs, double[] pt) {
        final long ltx = tx, ltz = tz;
        float[] height = t.height;
        int r = rec[c];
        point(c, land, worldSeed, ltx, ltz, pt);
        double p1x = pt[0], p1z = pt[1];
        point(r, land, worldSeed, ltx, ltz, pt);
        double p2x = pt[0], p2z = pt[1];
        double p0x, p0z, p3x, p3z;
        if (up[c] != NONE) {
            point(up[c], land, worldSeed, ltx, ltz, pt);
            p0x = pt[0];
            p0z = pt[1];
        } else {
            p0x = 2.0 * p1x - p2x;
            p0z = 2.0 * p1z - p2z;
        }
        if (chan[r] && rec[r] != r) {
            point(rec[r], land, worldSeed, ltx, ltz, pt);
            p3x = pt[0];
            p3z = pt[1];
        } else {
            p3x = 2.0 * p2x - p1x;
            p3z = 2.0 * p2z - p1z;
        }
        double len = Ops.hypot(p2x - p1x, p2z - p1z);
        int kk = Math.max((int) Math.ceil(len / SAMPLE), 2);
        int cap = kk + 1 + (int) (MOUTH_RUN / SAMPLE) + 2;
        double[] px = new double[cap], pz = new double[cap];
        for (int i = 0; i <= kk; i++) {
            double tt = (double) i / (double) kk;
            px[i] = cubicPt(p0x, p1x, p2x, p3x, tt);
            pz[i] = cubicPt(p0z, p1z, p2z, p3z, tt);
        }
        int np = kk + 1;
        if (!chan[r]) {
            double ux = (p2x - p1x) / Math.max(len, 1e-9), uz = (p2z - p1z) / Math.max(len, 1e-9);
            double run = 0.0;
            while (run < MOUTH_RUN && hsAt(height, px[np - 1], pz[np - 1]) > -MOUTH_DEPTH) {
                px[np] = px[np - 1] + ux * SAMPLE;
                pz[np] = pz[np - 1] + uz * SAMPLE;
                np++;
                run += SAMPLE;
            }
            double deepest = Double.POSITIVE_INFINITY;
            for (int i = 1; i < np; i++) {
                double hv = hsAt(height, px[i], pz[i]);
                if (deepest < 0.0 && hv > deepest + 0.3) {
                    np = Math.max(i, 2);
                    break;
                }
                if (hv < 0.0 || deepest < 0.0) deepest = Math.min(deepest, hv);
            }
        }
        int kp = np - 1;
        double half = halfAt(cells, c);
        double a = cells[c] / (double) Tile.STREAM_CELLS;
        double[] lev = new double[np];
        for (int i = 0; i <= kp; i++) {
            double ppx = px[i], ppz = pz[i];
            int ia = Math.max(i - 1, 0), ib = Math.min(i + 1, kp);
            double dx = px[ib] - px[ia], dz = pz[ib] - pz[ia];
            double l = Math.max(Ops.hypot(dx, dz), 1e-9);
            double nx = -dz / l, nz = dx / l;
            double low = hsAt(height, ppx, ppz);
            for (double off : new double[] {half + 2.0, half + 7.0, half + 14.0}) {
                low = Math.min(Math.min(low, hsAt(height, ppx + nx * off, ppz + nz * off)),
                        hsAt(height, ppx - nx * off, ppz - nz * off));
            }
            double mx = ppx + tx * SIZE, mz = ppz + tz * SIZE;
            double grows = 2.0 + 2.5 * Math.log(1.0 + a) + 0.16 * low;
            double cut = Math.min(grows, Tile.INCISE) * smooth(0.0, 24.0, low) * (0.25 + 0.75 * smooth(1.0, 4.0, a));
            double floor = low - cut;
            lev[i] = Math.min(Beds.strata(worldSeed, mx, mz, floor), floor);
        }
        Run run = new Run();
        run.px = Arrays.copyOf(px, np);
        run.pz = Arrays.copyOf(pz, np);
        run.lev = lev;
        run.len = np;
        run.pl = new double[np];
        for (int i = 0; i < np; i++) run.pl[i] = plainWide(worldSeed, px[i] + tx * SIZE, pz[i] + tz * SIZE, half);
        runs[c] = run;
    }

    private static long cellOf(float v) {
        return (long) Ops.round((double) v / CELL + (N / 2));
    }

    private static double levelAt(Run run, int i) {
        return Math.floor(Math.max(run.lev[i + 1], 0.0));
    }

    private static boolean related(int[] downs, int ka, int kb, int a, int b) {
        int oa = ka * RELATED, ob = kb * RELATED;
        for (int s = 0; s < RELATED; s++) if (downs[oa + s] == b) return true;
        for (int s = 0; s < RELATED; s++) if (downs[ob + s] == a) return true;
        for (int s = 0; s < RELATED; s++) {
            int x = downs[oa + s];
            if (x == NONE) continue;
            for (int u = 0; u < RELATED; u++) if (downs[ob + u] == x) return true;
        }
        return false;
    }

    private static int key(double v, int span, double g) {
        long k = (long) Math.floor((v + SIZE / 2.0 + MOUTH_RUN + Tile.REACH + g) / g);
        // (Rust: floor() as i32, then clamp)
        int ki = (int) Math.max(Math.min(k, Integer.MAX_VALUE), Integer.MIN_VALUE);
        return Math.max(0, Math.min(ki, span - 1));
    }

    private static double halfAt(double[] cells, int c) {
        return Tile.halfWidth((float) cells[c]);
    }

    private static double hsAt(float[] height, double x, double z) {
        return Ops.bicubic(height, N, z / CELL + (N / 2), x / CELL + (N / 2));
    }

    private static void point(int c, boolean[] land, long seed, long tx, long tz, double[] out) {
        double px = ((double) (c % N) - (double) (N / 2)) * CELL;
        double pz = ((double) (c / N) - (double) (N / 2)) * CELL;
        if (!land[c]) {
            out[0] = px;
            out[1] = pz;
            return;
        }
        long h = Ops.mix(seed, tx, tz, c, 0x7017L);
        out[0] = px + ((double) (h & 0xffffL) / 65535.0 - 0.5) * CELL * 0.56;
        out[1] = pz + ((double) ((h >>> 16) & 0xffffL) / 65535.0 - 0.5) * CELL * 0.56;
    }
}
