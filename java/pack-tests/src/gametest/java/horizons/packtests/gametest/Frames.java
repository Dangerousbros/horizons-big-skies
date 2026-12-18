package horizons.packtests.gametest;

import java.util.Arrays;
import java.util.Locale;

/**
 * What the pack's frames did, recorded by this test's own mixins (render thread only): each frame's start
 * ({@code GameRenderer.render}), Big Skies' sky pass ({@code SkyPass.afterLevel}) and Wilds' passes
 * ({@code WorldDrawn.frame}), each call's place in its frame and its time on the render thread. Nothing in the mods is
 * changed: the calls are only timed and counted.
 */
public final class Frames {
	private static final int KEEP = 8192;
	private static final long[] DELTAS = new long[KEEP];
	private static final long[] SKY = new long[KEEP], WILDS = new long[KEEP];
	private static int deltas, skies, wildses;
	private static long last = -1;

	/** This frame: the order of the calls (1 the first), 0 for none. */
	private static int step, skyStep, wildsStep;
	/** Frames since reset: Big Skies' pass then Wilds', Wilds' before the sky's, the sky's alone, Wilds' alone, neither. */
	private static long skyThenWilds, wildsThenSky, skyOnly, wildsOnly, neither, frames;
	private static long skyStart, wildsStart, skyRanBefore, wildsRanBefore;
	/** The sequence of the last full frame, for the results ("frame N: sky #1, wilds #2"). */
	private static String lastOrder = "none";

	private Frames() {
	}

	/** GameRenderer.render, at its head: the frame before has ended. */
	public static synchronized void frameStart() {
		long now = System.nanoTime();
		if (last >= 0) {
			DELTAS[deltas++ % KEEP] = now - last;
			endFrame();
		}
		last = now;
		step = 0;
		skyStep = 0;
		wildsStep = 0;
	}

	private static void endFrame() {
		frames++;
		if (skyStep > 0 && wildsStep > 0) {
			if (skyStep < wildsStep) {
				skyThenWilds++;
			} else {
				wildsThenSky++;
			}
		} else if (skyStep > 0) {
			skyOnly++;
		} else if (wildsStep > 0) {
			wildsOnly++;
		} else {
			neither++;
		}
		lastOrder = String.format(Locale.ROOT, "sky call #%d, Wilds call #%d", skyStep, wildsStep);
	}

	public static synchronized void skyHead(long ran) {
		skyStart = System.nanoTime();
		skyRanBefore = ran;
	}

	/** {@code ran}: Big Skies' own count of frames drawn; the call counts only when it drew. */
	public static synchronized void skyReturn(long ran) {
		if (ran != skyRanBefore) {
			SKY[skies++ % KEEP] = System.nanoTime() - skyStart;
			skyStep = ++step;
		}
	}

	public static synchronized void wildsHead(long drawn) {
		wildsStart = System.nanoTime();
		wildsRanBefore = drawn;
	}

	public static synchronized void wildsReturn(long drawn) {
		if (drawn != wildsRanBefore) {
			WILDS[wildses++ % KEEP] = System.nanoTime() - wildsStart;
			wildsStep = ++step;
		}
	}

	public static synchronized void reset() {
		deltas = 0;
		skies = 0;
		wildses = 0;
		last = -1;
		skyThenWilds = wildsThenSky = skyOnly = wildsOnly = neither = frames = 0;
	}

	/** Mean and 95th percentile of the frame interval, ms, and the frames. */
	public static synchronized double[] frameTimes() {
		return stats(DELTAS, deltas);
	}

	public static synchronized double[] skyCost() {
		return stats(SKY, skies);
	}

	public static synchronized double[] wildsCost() {
		return stats(WILDS, wildses);
	}

	/** Frames: sky then Wilds, Wilds then sky, the sky alone, Wilds alone, neither, all. */
	public static synchronized long[] order() {
		return new long[]{skyThenWilds, wildsThenSky, skyOnly, wildsOnly, neither, frames};
	}

	public static synchronized String lastOrder() {
		return lastOrder;
	}

	private static double[] stats(long[] a, int count) {
		int n = Math.min(count, KEEP);
		if (n == 0) {
			return new double[]{0, 0, 0};
		}
		long[] c = Arrays.copyOf(a, n);
		Arrays.sort(c);
		double sum = 0;
		for (long v : c) {
			sum += v;
		}
		return new double[]{sum / n / 1e6, c[Math.min(n - 1, (int) (n * 0.95))] / 1e6, n};
	}
}
