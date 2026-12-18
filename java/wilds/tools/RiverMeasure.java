import java.awt.image.BufferedImage;
import java.io.File;
import java.util.Locale;
import javax.imageio.ImageIO;

/**
 * How readable a river's flow is in four frames 0.4 s apart, scored the same way for Horizon's preview and the Java
 * gametest: {@code java RiverMeasure.java <plain> <frame0> <frame1> <frame2> <frame3>}. The plain frame (the water's
 * look off; the preview's bare picture) finds the water: blue and darker than the sky (b > r + 25, b > g, light under 150). Over the water, not foam:
 * <ul>
 *   <li>the streaks: the spread of the light along the water (its standard deviation, and that over its mean);</li>
 *   <li>the motion: the mean change of light between frames 0.4 s apart, and the share of pixels changing by more
 *   than 2 levels (the Rust's test's measure) and by more than 12 (plain to the eye).</li>
 * </ul>
 */
public final class RiverMeasure {
	public static void main(String[] args) throws Exception {
		BufferedImage plain = ImageIO.read(new File(args[0]));
		BufferedImage[] f = new BufferedImage[args.length - 1];
		for (int k = 1; k < args.length; k++) {
			f[k - 1] = ImageIO.read(new File(args[k]));
		}
		int w = plain.getWidth(), h = plain.getHeight();
		boolean[] water = new boolean[w * h];
		int n = 0, foam = 0;
		for (int y = 0; y < h; y++) {
			for (int x = 0; x < w; x++) {
				int p = plain.getRGB(x, y);
				int r = p >> 16 & 255, g = p >> 8 & 255, b = p & 255;
				if (b > r + 25 && b > g && luma(p) < 150) {
					int q = f[0].getRGB(x, y);
					if ((q >> 16 & 255) > 170 && (q >> 8 & 255) > 170 && (q & 255) > 170) {
						foam++;
						continue;
					}
					water[y * w + x] = true;
					n++;
				}
			}
		}
		double sum = 0, sq = 0;
		for (int i = 0; i < w * h; i++) {
			if (water[i]) {
				double l = luma(f[0].getRGB(i % w, i / w));
				sum += l;
				sq += l * l;
			}
		}
		double mean = sum / n, sd = Math.sqrt(Math.max(sq / n - mean * mean, 0));
		double change = 0, over2 = 0, over12 = 0;
		int pairs = 0;
		for (int k = 0; k + 1 < f.length; k++) {
			for (int i = 0; i < w * h; i++) {
				if (!water[i]) {
					continue;
				}
				int a = f[k].getRGB(i % w, i / w), b = f[k + 1].getRGB(i % w, i / w);
				change += Math.abs(luma(a) - luma(b));
				int d = Math.max(Math.abs((a >> 16 & 255) - (b >> 16 & 255)), Math.max(Math.abs((a >> 8 & 255) - (b >> 8 & 255)), Math.abs((a & 255) - (b & 255))));
				over2 += d > 2 ? 1 : 0;
				over12 += d > 12 ? 1 : 0;
			}
			pairs++;
		}
		double m = (double) n * pairs;
		System.out.printf(Locale.ROOT, "water %d px (+%d foam, %.1f%%); light mean %.1f, spread %.2f (%.3f of the mean); 0.4 s on: mean change %.2f, %.1f%% change >2, %.1f%% change >12%n",
				n, foam, 100.0 * foam / (n + foam), mean, sd, sd / mean, change / m, 100 * over2 / m, 100 * over12 / m);
	}

	private static double luma(int p) {
		return 0.2126 * (p >> 16 & 255) + 0.7152 * (p >> 8 & 255) + 0.0722 * (p & 255);
	}
}
