package horizons.ranges.proof;

import java.awt.image.BufferedImage;
import java.io.File;
import horizons.ranges.map.Column;
import horizons.ranges.map.World;
import javax.imageio.ImageIO;

/**
 * The Java port's columns drawn with the Rust preview's own shading (render.rs `view`, --mode shade, step over 2),
 * at the same points, so the two pictures can be set side by side.
 * Args: SEED CX CZ SIZE STEP OUT.png
 */
public final class Render {
    public static void main(String[] args) throws Exception {
        long seed = Long.parseLong(args[0]);
        double cx = Double.parseDouble(args[1]), cz = Double.parseDouble(args[2]);
        double size = Double.parseDouble(args[3]), step = Double.parseDouble(args[4]);
        int n = (int) Math.floor(size / step);
        World world = World.of(seed);
        double x0 = cx - size / 2, z0 = cz - size / 2;
        double[] g = new double[n * n], w = new double[n * n];
        java.util.stream.IntStream.range(0, n).parallel().forEach(i -> {
            for (int j = 0; j < n; j++) {
                int x = (int) Math.floor(x0 + j * step), z = (int) Math.floor(z0 + i * step);
                Column c = world.column(x, z);
                // render.rs `heights`
                double gg = c.cut ? Math.floor(c.bottom) : Math.ceil(c.ground);
                double ww = c.water != Column.DRY ? c.water : gg < 63 ? 63 : -Double.MAX_VALUE;
                g[i * n + j] = gg;
                w[i * n + j] = ww;
            }
        });
        BufferedImage img = new BufferedImage(n, n, BufferedImage.TYPE_INT_RGB);
        for (int i = 0; i < n; i++)
            for (int j = 0; j < n; j++) {
                int k = i * n + j;
                double gx = (g[i * n + Math.min(j + 1, n - 1)] - g[i * n + Math.max(j - 1, 0)]) / (j == 0 || j == n - 1 ? 1 : 2);
                double gz = (g[Math.min(i + 1, n - 1) * n + j] - g[Math.max(i - 1, 0) * n + j]) / (i == 0 || i == n - 1 ? 1 : 2);
                gx /= step;
                gz /= step;
                double sh = Math.max(0.0, Math.min(1.3, 0.6 + 0.9 * (-gx - gz)));
                double h = Math.max(0.0, Math.min(1.0, (g[k] - 40.0) / 260.0));
                double[] p = {(90 + 150 * h) * sh, (140 + 60 * h - 40 * h * h) * sh, (70 + 120 * h) * sh};
                if (w[k] > g[k]) p = w[k] <= 64 ? new double[] {45, 95, 200} : new double[] {0, 220, 255};
                int rgb = 0;
                for (double v : p) rgb = (rgb << 8) | (int) Math.max(0, Math.min(255, v));
                img.setRGB(j, i, rgb);
            }
        ImageIO.write(img, "png", new File(args[5]));
    }
}
