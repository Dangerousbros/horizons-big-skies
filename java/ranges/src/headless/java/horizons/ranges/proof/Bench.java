package horizons.ranges.proof;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.atomic.AtomicLong;
import horizons.ranges.map.Column;
import horizons.ranges.map.Tile;
import horizons.ranges.map.World;

/**
 * The Java side of ranges-preview's `bench` / `jbench`: warm ns per column over the same 3 x 128 x 128 points, cold
 * tile builds, and (beyond the Rust bench) columns and tiles on several threads.
 * Usage: Bench SEED WARM_COLUMNS ROUNDS COLD_TILES THREADS
 */
public final class Bench {
    static volatile float sink;

    public static void main(String[] args) throws Exception {
        long seed = Long.parseLong(args[0]);
        int warm = Integer.parseInt(args[1]);
        int rounds = Integer.parseInt(args[2]);
        int cold = Integer.parseInt(args[3]);
        int threads = Integer.parseInt(args[4]);
        World world = new World(seed);
        long t0 = System.nanoTime();
        world.home();
        System.out.printf("home tile (cold JVM, includes JIT warm-up): %.0f ms%n", ms(t0));
        int[] xs = new int[3 * 128 * 128], zs = new int[xs.length];
        int[][] sites = {{-15504, -1296}, {14050, 1100}, {10592, -19744}};
        int k = 0;
        for (int[] s : sites)
            for (int i = -64; i < 64; i++)
                for (int j = -64; j < 64; j++) {
                    xs[k] = s[0] + i * 4;
                    zs[k] = s[1] + j * 4;
                    k++;
                }
        t0 = System.nanoTime();
        Column c = new Column();
        for (int i = 0; i < xs.length; i++) world.column(xs[i], zs[i], c);
        System.out.printf("first touch (builds the tiles): %.0f ms, %d tiles%n", ms(t0), world.tilesBuilt());
        double[] perRound = new double[rounds];
        for (int r = 0; r < rounds; r++) {
            t0 = System.nanoTime();
            float acc = 0;
            for (int n = 0, i = 0; n < warm; n++) {
                world.column(xs[i], zs[i], c);
                acc += c.ground;
                if (++i == xs.length) i = 0;
            }
            sink = acc;
            perRound[r] = (System.nanoTime() - t0) / (double) warm;
            System.out.printf("round %d: column %.1f ns%n", r, perRound[r]);
        }
        double[] sorted = perRound.clone();
        Arrays.sort(sorted);
        System.out.printf("warm: %.1f ns/column median of %d rounds (best %.1f)%n", sorted[rounds / 2], rounds, sorted[0]);

        if (cold > 0) {
            double[] coldCol = new double[cold];
            for (int tx = 1; tx <= cold; tx++) {
                double[] p = world.unwarp(tx * Tile.SIZE, 0.0);
                t0 = System.nanoTime();
                world.column((int) Math.round(p[0]), (int) Math.round(p[1]), c);
                coldCol[tx - 1] = ms(t0);
            }
            stats("cold", "ms/column", coldCol);
            double[] tiles = new double[cold];
            for (int tz = 1; tz <= cold; tz++) {
                t0 = System.nanoTime();
                world.tile(0, tz);
                tiles[tz - 1] = ms(t0);
            }
            stats("tile", "ms/tile", tiles);
        }

        if (threads > 1) {
            ExecutorService pool = Executors.newFixedThreadPool(threads);
            // columns on every thread at once (each its own share of the points)
            for (int r = 0; r < 3; r++) {
                AtomicLong total = new AtomicLong();
                List<Future<?>> fs = new ArrayList<>();
                t0 = System.nanoTime();
                for (int th = 0; th < threads; th++) {
                    final int off = th * 977;
                    fs.add(pool.submit(() -> {
                        Column cc = new Column();
                        float acc = 0;
                        for (int n = 0, i = off % xs.length; n < warm / threads; n++) {
                            world.column(xs[i], zs[i], cc);
                            acc += cc.ground;
                            if (++i == xs.length) i = 0;
                        }
                        sink = acc;
                        total.addAndGet(warm / threads);
                    }));
                }
                for (Future<?> f : fs) f.get();
                double secs = (System.nanoTime() - t0) / 1e9;
                System.out.printf("%d threads: %.1f ns/column wall (%.0f columns/s)%n", threads, secs * 1e9 / total.get(), total.get() / secs);
            }
            // tiles built at once on several threads (fresh world, warm JIT)
            World fresh = new World(seed + 1);
            int n = Math.min(threads, 8);
            List<Future<?>> fs = new ArrayList<>();
            t0 = System.nanoTime();
            for (int i = 0; i < n; i++) {
                final int tz = i;
                fs.add(pool.submit(() -> fresh.tile(5, tz)));
            }
            for (Future<?> f : fs) f.get();
            System.out.printf("%d tiles at once on %d threads: %.0f ms wall (%.0f ms a tile)%n", n, n, ms(t0), ms(t0) / n);
            pool.shutdown();
        }
    }

    static double ms(long t0) {
        return (System.nanoTime() - t0) / 1e6;
    }

    static void stats(String label, String unit, double[] s) {
        double[] v = s.clone();
        Arrays.sort(v);
        int n = v.length;
        System.out.printf("%s: %.1f %s median over %d samples (%.1f..%.1f)%n", label, (v[(n - 1) / 2] + v[n / 2]) / 2, unit, n, v[0], v[n - 1]);
    }
}
