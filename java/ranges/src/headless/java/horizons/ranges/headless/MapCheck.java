package horizons.ranges.headless;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import horizons.ranges.map.Column;
import horizons.ranges.map.Tile;
import horizons.ranges.map.TileGen;
import horizons.ranges.map.World;

/**
 * The map core against the Rust original, headless (gradlew :ranges:mapCheck, part of check):
 *
 * <ol>
 *   <li><b>Tiles against Rust.</b> The nine tiles of ranges/tools/preview/tests/tile_golden.rs (seeds 20261112, 42, -7;
 *       tiles 0 0, 1 -1, -2 3), fingerprinted exactly as the Rust test does (FNV-1a 64 over the f32 and u32 bits,
 *       little-endian), against its golden file tile_hashes.txt in the Rust tree. When the Rust tile build changes and
 *       its golden is regenerated, this fails until the Java port follows.
 *   <li><b>Columns against Rust.</b> column_golden.rs's grid (five sites, every 17th column over 1025 blocks)
 *       through the Java {@code column()}, Rust's full {@code column()} with the landforms, hashed exactly as that test
 *       does (twelve fields quantised to 1/1024), against its golden {@link #BASE_COLUMNS}, 0x4999d95b361a2ea8.
 * </ol>
 */
public final class MapCheck {
    /** FNV-1a 64 of the column grid: the Rust golden of ranges/tools/preview/tests/column_golden.rs. */
    static final long BASE_COLUMNS = 0x4999d95b361a2ea8L;

    static long fnv(long hash, int value) {
        for (int i = 0; i < 4; i++) {
            hash ^= (value >>> (8 * i)) & 0xFF;
            hash *= 0x0100_0000_01b3L;
        }
        return hash;
    }

    static final long FNV0 = 0xcbf2_9ce4_8422_2325L;

    static long floats(long h, float[]... arrays) {
        for (float[] a : arrays)
            for (float f : a) h = fnv(h, Float.floatToRawIntBits(f));
        return h;
    }

    static long ints(long h, int[] a) {
        for (int v : a) h = fnv(h, v);
        return h;
    }

    static String tileLine(long seed, int tx, int tz) {
        Tile t = TileGen.generate(seed, tx, tz);
        long height = floats(FNV0, t.height);
        long receivers = ints(FNV0, t.receivers);
        long basins = ints(FNV0, t.basin);
        long climate = floats(FNV0, t.temperature, t.humidity, t.continentalness, t.erosion, t.weirdness, t.toSea);
        return String.format("%d %d %d %016x %016x %016x %016x", seed, tx, tz, height, receivers, basins, climate);
    }

    static int quantise(float v) {
        if (v == Float.MAX_VALUE) return Integer.MAX_VALUE;
        // as Rust's (f64::from(v) * 1024.0).round() as i32: half away from zero, saturating
        double q = Math.signum((double) v) * Math.floor(Math.abs((double) v) * 1024.0 + 0.5);
        if (q >= Integer.MAX_VALUE) return Integer.MAX_VALUE;
        if (q <= Integer.MIN_VALUE) return Integer.MIN_VALUE;
        return (int) q;
    }

    static long baseColumns() {
        long h = FNV0;
        World world = World.of(20261112L);
        Column c = new Column();
        int[][] sites = {{0, 0}, {-15_504, -1_296}, {14_050, 1_100}, {10_592, -19_744}, {-22_446, 23_436}};
        for (int[] s : sites)
            for (int z = -512; z <= 512; z += 17)
                for (int x = -512; x <= 512; x += 17) {
                    world.column(s[0] + x, s[1] + z, c);
                    float[] f = {c.ground, c.water, c.temperature, c.humidity, c.continentalness, c.erosion, c.weirdness,
                            c.toWater, c.slope, c.bottom, c.currentX, c.currentZ};
                    for (float v : f) h = fnv(h, quantise(v));
                }
        return h;
    }

    /** Every {@link horizons.ranges.headless.checks.Check} in the checks package (one file per area), in name order. */
    static boolean runChecks(List<String> out) {
        boolean ok = true;
        try {
            java.net.URL url = MapCheck.class.getResource("checks");
            Path dir = Path.of(url.toURI());
            List<String> names;
            try (var files = Files.list(dir)) {
                names = files.map(f -> f.getFileName().toString()).filter(n -> n.endsWith(".class") && !n.contains("$"))
                        .map(n -> n.substring(0, n.length() - 6)).sorted().toList();
            }
            for (String n : names) {
                Class<?> k = Class.forName("horizons.ranges.headless.checks." + n);
                if (!horizons.ranges.headless.checks.Check.class.isAssignableFrom(k) || k.isInterface()) continue;
                var check = (horizons.ranges.headless.checks.Check) k.getDeclaredConstructor().newInstance();
                long t0 = System.nanoTime();
                boolean pass;
                try {
                    pass = check.run(out);
                } catch (Throwable e) {
                    out.add(check.name() + ": threw " + e);
                    e.printStackTrace();
                    pass = false;
                }
                out.add(String.format("%s: %s (%.1f s)", check.name(), pass ? "PASS" : "FAIL", (System.nanoTime() - t0) / 1e9));
                System.out.println(out.get(out.size() - 1));
                ok &= pass;
            }
        } catch (Exception e) {
            out.add("checks: could not run: " + e);
            ok = false;
        }
        return ok;
    }

    public static void main(String[] args) throws IOException {
        List<String> out = new ArrayList<>();
        boolean ok = true;
        List<String> expected = Files.readAllLines(Path.of(args[0])).stream()
                .filter(l -> !l.isBlank() && !l.startsWith("#")).toList();
        long[] seeds = {20261112L, 42L, -7L};
        int[][] tiles = {{0, 0}, {1, -1}, {-2, 3}};
        int k = 0, matched = 0;
        for (long seed : seeds)
            for (int[] t : tiles) {
                long t0 = System.nanoTime();
                String line = tileLine(seed, t[0], t[1]);
                String want = k < expected.size() ? expected.get(k) : "(missing)";
                boolean same = line.equals(want);
                matched += same ? 1 : 0;
                String msg = String.format("tile %s: %s (%.1f s)%s", line, same ? "matches Rust" : "DIFFERS",
                        (System.nanoTime() - t0) / 1e9, same ? "" : "\n    Rust: " + want);
                System.out.println(msg);
                out.add(msg);
                k++;
            }
        ok &= matched == expected.size() && expected.size() == 9;
        out.add(String.format("tiles: %d/%d match the Rust golden", matched, expected.size()));

        long t0 = System.nanoTime();
        long base = baseColumns();
        boolean baseOk = base == BASE_COLUMNS;
        out.add(String.format("columns (Rust column_golden): %016x %s (expected %016x, %.1f s)", base, baseOk ? "matches" : "DIFFERS",
                BASE_COLUMNS, (System.nanoTime() - t0) / 1e9));
        ok &= baseOk;

        ok &= runChecks(out);

        out.add(ok ? "mapCheck: PASS" : "mapCheck: FAIL");
        out.forEach(System.out::println);
        String report = System.getProperty("ranges.report");
        if (report != null) {
            Files.createDirectories(Path.of(report).getParent());
            Files.write(Path.of(report), out);
        }
        if (!ok) System.exit(1);
    }
}
