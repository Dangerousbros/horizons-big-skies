package horizons.ranges.proof;

import java.awt.image.BufferedImage;
import java.io.File;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import javax.imageio.ImageIO;
import horizons.ranges.map.Column;
import horizons.ranges.map.Tile;
import horizons.ranges.map.World;

/**
 * Compares the Java port with dumps from the Rust (ranges-preview jtile / jdump, see RESULTS.md).
 * Usage: Parity DUMPS_DIR [OUT_DOCS_DIR]
 */
public final class Parity {
    static final long SEED = 20261112L;

    public static void main(String[] args) throws IOException {
        Path dir = Path.of(args[0]);
        Path docs = args.length > 1 ? Path.of(args[1]) : null;
        World world = World.of(SEED);
        long t0 = System.nanoTime();
        Tile t = world.tile(0, 0);
        System.out.printf("java tile 0 0 built in %.0f ms%n", (System.nanoTime() - t0) / 1e6);
        double[] home = world.home();
        System.out.printf("java home %s %s%n", home[0], home[1]);
        compareTile(t, dir.resolve("tile00.bin"));
        compareGrid(world, dir.resolve("grid32.bin"), -8192, -8192, 32, 512, 512, "grid32 (16 km square round spawn, every 32nd column)", docs);
        compareGrid(world, dir.resolve("fine1.bin"), -15760, -1552, 1, 256, 256, "fine1 (256 x 256 columns at the bench's first site)", null);
    }

    static FloatBuf read(Path p) throws IOException {
        ByteBuffer b = ByteBuffer.wrap(Files.readAllBytes(p)).order(ByteOrder.LITTLE_ENDIAN);
        return new FloatBuf(b);
    }

    record FloatBuf(ByteBuffer b) {
        float f() { return b.getFloat(); }
        int i() { return b.getInt(); }
    }

    static void compareTile(Tile t, Path p) throws IOException {
        FloatBuf r = read(p);
        String[] names = {"height", "eased", "calm", "trough", "temperature", "humidity", "continentalness", "erosion", "weirdness", "to_sea", "area"};
        float[][] grids = {t.height, t.eased, t.calm, t.trough, t.temperature, t.humidity, t.continentalness, t.erosion, t.weirdness, t.toSea, t.area};
        int n = Tile.N * Tile.N;
        System.out.println("-- tile 0 0 fields: max |diff|, mean |diff|, exact share");
        for (int g = 0; g < grids.length; g++) {
            double max = 0, sum = 0;
            int exact = 0;
            for (int c = 0; c < n; c++) {
                float rv = r.f();
                double d = Math.abs(rv - grids[g][c]);
                if (rv == grids[g][c]) exact++;
                max = Math.max(max, d);
                sum += d;
            }
            System.out.printf("  %-16s max %.6g  mean %.3g  exact %.4f%n", names[g], max, sum / n, exact / (double) n);
        }
        int pieces = r.i(), links = r.i();
        System.out.printf("  pieces rust %d java %d; links rust %d java %d%n", pieces, t.pieceCount, links, t.linkCount);
        if (pieces == t.pieceCount) {
            int exact = 0;
            double maxLevel = 0;
            for (int p2 = 0; p2 < pieces; p2++) {
                int o = p2 * Tile.PS;
                float[] rv = new float[10];
                for (int k = 0; k < 10; k++) rv[k] = r.f();
                float[] jv = {t.pieces[o + Tile.AX], t.pieces[o + Tile.AZ], t.pieces[o + Tile.BX], t.pieces[o + Tile.BZ],
                        t.pieces[o + Tile.LEVEL], t.pieces[o + Tile.HALF], t.pieces[o + Tile.DEPTH], t.pieces[o + Tile.STEP],
                        t.pieces[o + Tile.WALL], t.pieces[o + Tile.PLAIN]};
                boolean same = true;
                for (int k = 0; k < 10; k++) same &= rv[k] == jv[k] || (Float.isNaN(rv[k]) && Float.isNaN(jv[k]));
                if (same) exact++;
                maxLevel = Math.max(maxLevel, Math.abs(rv[4] - jv[4]));
            }
            System.out.printf("  pieces bit-identical: %d of %d; max level diff %.3g%n", exact, pieces, maxLevel);
        }
    }

    static final String[] FIELDS = {"ground", "water", "bottom", "temperature", "humidity", "continentalness", "erosion",
            "weirdness", "to_water", "to_sea", "tier", "slope"};

    static void compareGrid(World world, Path p, int x0, int z0, int step, int nx, int nz, String label, Path docs) throws IOException {
        FloatBuf r = read(p);
        int nf = 14;
        int total = nx * nz;
        double[] max = new double[12], sum = new double[12];
        int[] exact = new int[12];
        int blockSame = 0, waterSame = 0, within01 = 0;
        float[] rg = new float[total], jg = new float[total], rw = new float[total], jw = new float[total];
        long t0 = System.nanoTime();
        for (int j = 0; j < nz; j++)
            for (int i = 0; i < nx; i++) {
                int x = x0 + i * step, z = z0 + j * step;
                double[] mp = world.mapPoint(x, z);
                Column c = world.baseAtMap(mp[0], mp[1]);
                float[] jv = {c.ground, c.water, c.bottom, c.temperature, c.humidity, c.continentalness, c.erosion, c.weirdness,
                        c.toWater, c.toSea, c.tier, c.slope};
                float[] rv = new float[nf];
                for (int k = 0; k < nf; k++) rv[k] = r.f();
                for (int k = 0; k < 12; k++) {
                    double d = Math.abs((double) rv[k] - jv[k]);
                    if (rv[k] == jv[k]) exact[k]++;
                    max[k] = Math.max(max[k], d);
                    sum[k] += d;
                }
                if (Math.floor(rv[0]) == Math.floor(jv[0])) blockSame++;
                if (Math.abs(rv[0] - jv[0]) <= 0.01) within01++;
                if ((rv[1] == Column.DRY) == (jv[1] == Column.DRY) && Math.floor(rv[1]) == Math.floor(jv[1])) waterSame++;
                int at = j * nx + i;
                rg[at] = rv[0];
                jg[at] = jv[0];
                rw[at] = rv[1];
                jw[at] = jv[1];
            }
        System.out.printf("-- %s: %d columns (java %.1f s incl. tile builds)%n", label, total, (System.nanoTime() - t0) / 1e9);
        for (int k = 0; k < 12; k++)
            System.out.printf("  %-16s max %.6g  mean %.3g  exact %.4f%n", FIELDS[k], max[k], sum[k] / total, exact[k] / (double) total);
        System.out.printf("  ground: same block (floor) %.5f, within 0.01 block %.5f; water: same block and wet/dry %.5f%n",
                blockSame / (double) total, within01 / (double) total, waterSame / (double) total);
        if (docs != null) {
            Files.createDirectories(docs);
            png(rg, rw, nx, nz, docs.resolve("heightmap-rust.png").toFile());
            png(jg, jw, nx, nz, docs.resolve("heightmap-java.png").toFile());
            diffPng(rg, jg, nx, nz, docs.resolve("heightmap-diff.png").toFile());
        }
    }

    /** A shaded heightmap: sea blue by depth, land green to brown to white by height, streams blue, hill-shaded. */
    static void png(float[] g, float[] w, int nx, int nz, File out) throws IOException {
        BufferedImage img = new BufferedImage(nx, nz, BufferedImage.TYPE_INT_RGB);
        for (int j = 0; j < nz; j++)
            for (int i = 0; i < nx; i++) {
                float h = g[j * nx + i];
                float west = g[j * nx + Math.max(i - 1, 0)], north = g[Math.max(j - 1, 0) * nx + i];
                double shade = Math.max(0.55, Math.min(1.25, 1.0 + 0.06 * ((h - west) + (h - north))));
                int rgb;
                if (w[j * nx + i] != Column.DRY) rgb = rgb(40, 90, 220, 1.0);
                else if (h < 63.0f) {
                    double d = Math.min(1.0, (63.0 - h) / 30.0);
                    rgb = rgb((int) (60 - 40 * d), (int) (130 - 80 * d), (int) (200 - 60 * d), 1.0);
                } else {
                    double u = Math.min(1.0, (h - 63.0) / 200.0);
                    int r = (int) (u < 0.5 ? 70 + 2 * u * 100 : 170 + (u - 0.5) * 2 * 80);
                    int gg = (int) (u < 0.5 ? 140 - 2 * u * 30 : 110 + (u - 0.5) * 2 * 140);
                    int b = (int) (u < 0.5 ? 60 + 2 * u * 10 : 70 + (u - 0.5) * 2 * 180);
                    rgb = rgb(r, gg, b, shade);
                }
                img.setRGB(i, j, rgb);
            }
        ImageIO.write(img, "png", out);
    }

    static void diffPng(float[] a, float[] b, int nx, int nz, File out) throws IOException {
        BufferedImage img = new BufferedImage(nx, nz, BufferedImage.TYPE_INT_RGB);
        for (int k = 0; k < nx * nz; k++) {
            double d = Math.abs(a[k] - b[k]);
            int rgb = d == 0 ? 0x202020 : d < 0.01 ? 0x406040 : d < 1 ? 0xC0C040 : 0xFF3030;
            img.setRGB(k % nx, k / nx, rgb);
        }
        ImageIO.write(img, "png", out);
    }

    static int rgb(int r, int g, int b, double s) {
        r = Math.max(0, Math.min(255, (int) (r * s)));
        g = Math.max(0, Math.min(255, (int) (g * s)));
        b = Math.max(0, Math.min(255, (int) (b * s)));
        return (r << 16) | (g << 8) | b;
    }
}
