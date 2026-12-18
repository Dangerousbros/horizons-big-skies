package horizons.wilds.gametest;

import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import javax.imageio.ImageIO;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.screenshot.TestScreenshotOptions;

/** What the Wilds client gametests share: which run, screenshots, and comparing them. */
final class Shots {
	static final int W = 960, H = 540;

	private Shots() {
	}

	/** Whether the test named runs ({@code -PwildsTests=water,wind}; all when not given). */
	static boolean selected(String name) {
		String s = System.getProperty("wilds.gametests");
		return s == null || s.isBlank() || Arrays.asList(s.split(",")).contains(name);
	}

	static Path shot(ClientGameTestContext context, String name) {
		return context.takeScreenshot(TestScreenshotOptions.of(name).withSize(W, H));
	}

	/** Percent of pixels that differ noticeably between two screenshots. */
	static double diff(Path p, Path q) {
		return diff(p, q, null);
	}

	/** As {@link #diff(Path, Path)}, counting only where {@code mask} is true (all, when null). */
	static double diff(Path p, Path q, boolean[] mask) {
		BufferedImage a = read(p), b = read(q);
		int w = Math.min(a.getWidth(), b.getWidth()), h = Math.min(a.getHeight(), b.getHeight());
		long changed = 0, all = 0;
		for (int y = 0; y < h; y++) {
			for (int x = 0; x < w; x++) {
				if (mask != null && !mask[y * w + x]) {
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

	/** Where two screenshots differ noticeably. */
	static boolean[] differs(Path p, Path q) {
		BufferedImage a = read(p), b = read(q);
		int w = Math.min(a.getWidth(), b.getWidth()), h = Math.min(a.getHeight(), b.getHeight());
		boolean[] m = new boolean[w * h];
		for (int y = 0; y < h; y++) {
			for (int x = 0; x < w; x++) {
				m[y * w + x] = delta(a.getRGB(x, y), b.getRGB(x, y)) > 24;
			}
		}
		return m;
	}

	static int delta(int u, int v) {
		return Math.abs((u >> 16 & 255) - (v >> 16 & 255)) + Math.abs((u >> 8 & 255) - (v >> 8 & 255)) + Math.abs((u & 255) - (v & 255));
	}

	static BufferedImage read(Path p) {
		try {
			return ImageIO.read(p.toFile());
		} catch (IOException e) {
			throw new RuntimeException(e);
		}
	}

	static void write(Path file, List<String> lines) {
		try {
			Files.write(file, lines);
		} catch (IOException e) {
			throw new RuntimeException(e);
		}
	}
}
