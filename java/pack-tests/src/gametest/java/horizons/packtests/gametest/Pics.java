package horizons.packtests.gametest;

import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Path;
import javax.imageio.ImageIO;

/** Reading the screenshots: where the land and water are (below the horizon), what changed, and the foam's white. */
final class Pics {
	private Pics() {
	}

	static BufferedImage read(Path p) {
		try {
			return ImageIO.read(p.toFile());
		} catch (IOException e) {
			throw new RuntimeException(e);
		}
	}

	/**
	 * The horizon's row for a camera pitched {@code pitch} degrees down with a vertical field of view of {@code fov}
	 * degrees, in a picture {@code h} high (clamped to the picture).
	 */
	static int horizon(float pitch, float fov, int h) {
		double row = h / 2.0 - Math.tan(Math.toRadians(pitch)) / Math.tan(Math.toRadians(fov / 2.0)) * h / 2.0;
		return (int) Math.max(0, Math.min(h - 1, Math.round(row)));
	}

	static int delta(int u, int v) {
		return Math.abs((u >> 16 & 255) - (v >> 16 & 255)) + Math.abs((u >> 8 & 255) - (v >> 8 & 255)) + Math.abs((u & 255) - (v & 255));
	}

	/** Percent of the pixels from row {@code from} down that differ noticeably. */
	static double changedBelow(Path p, Path q, int from) {
		BufferedImage a = read(p), b = read(q);
		int w = Math.min(a.getWidth(), b.getWidth()), h = Math.min(a.getHeight(), b.getHeight());
		long changed = 0, all = 0;
		for (int y = Math.max(from, 0); y < h; y++) {
			for (int x = 0; x < w; x++) {
				all++;
				if (delta(a.getRGB(x, y), b.getRGB(x, y)) > 24) {
					changed++;
				}
			}
		}
		return all == 0 ? 0 : 100.0 * changed / all;
	}

	/**
	 * Percent of the pixels from row {@code from} down that differ noticeably between {@code p} and {@code q}, counting
	 * only where {@code m} and {@code n} differ too (what one mod's passes draw: its own pixels).
	 */
	static double changedWhere(Path p, Path q, Path m, Path n, int from) {
		BufferedImage a = read(p), b = read(q), c = read(m), d = read(n);
		long changed = 0, all = 0;
		for (int y = Math.max(from, 0); y < a.getHeight(); y++) {
			for (int x = 0; x < a.getWidth(); x++) {
				if (delta(c.getRGB(x, y), d.getRGB(x, y)) <= 24) {
					continue;
				}
				all++;
				if (delta(a.getRGB(x, y), b.getRGB(x, y)) > 24) {
					changed++;
				}
			}
		}
		return all == 0 ? 0 : 100.0 * changed / all;
	}

	/** Percent of all pixels that differ noticeably. */
	static double changed(Path p, Path q) {
		return changedBelow(p, q, 0);
	}

	/** Foam: bright, white or blue-white (not sand, whose blue is well under its red). */
	static boolean foamy(int c) {
		int r = c >> 16 & 255, g = c >> 8 & 255, b = c & 255;
		int lo = Math.min(r, Math.min(g, b)), hi = Math.max(r, Math.max(g, b));
		return lo >= 165 && b >= r - 5 && hi - lo <= 80;
	}

	/** Pixels from row {@code from} down that are foam in {@code p} and not in {@code q}. */
	static int foamAdded(Path p, Path q, int from) {
		BufferedImage a = read(p), b = read(q);
		int n = 0;
		for (int y = Math.max(from, 0); y < Math.min(a.getHeight(), b.getHeight()); y++) {
			for (int x = 0; x < Math.min(a.getWidth(), b.getWidth()); x++) {
				if (foamy(a.getRGB(x, y)) && !foamy(b.getRGB(x, y))) {
					n++;
				}
			}
		}
		return n;
	}

	/** Percent of the pixels from row {@code from} down that are blue-dominant (water, in most biomes). */
	static double blueBelow(Path p, int from) {
		BufferedImage a = read(p);
		long n = 0, all = 0;
		for (int y = Math.max(from, 0); y < a.getHeight(); y++) {
			for (int x = 0; x < a.getWidth(); x++) {
				int c = a.getRGB(x, y);
				int r = c >> 16 & 255, g = c >> 8 & 255, b = c & 255;
				all++;
				if (b > r + 10 && b > g) {
					n++;
				}
			}
		}
		return all == 0 ? 0 : 100.0 * n / all;
	}

	/** The mean brightness (0 to 255) of the rows above {@code to}: the sky, for a sanity check that it is drawn. */
	static double skyBrightness(Path p, int to) {
		BufferedImage a = read(p);
		double sum = 0;
		long n = 0;
		for (int y = 0; y < Math.min(to, a.getHeight()); y++) {
			for (int x = 0; x < a.getWidth(); x++) {
				int c = a.getRGB(x, y);
				sum += ((c >> 16 & 255) + (c >> 8 & 255) + (c & 255)) / 3.0;
				n++;
			}
		}
		return n == 0 ? 0 : sum / n;
	}
}
