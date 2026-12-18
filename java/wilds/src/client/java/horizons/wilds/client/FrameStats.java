package horizons.wilds.client;

/** Frame-to-frame times, as Sodium draws terrain (for the gametest's with/without comparison). */
public final class FrameStats {
	private static final int N = 4096;
	private static final long[] DELTAS = new long[N];
	private static int count;
	private static long last = -1;

	private FrameStats() {
	}

	public static synchronized void frame(long nanos) {
		if (last >= 0) {
			DELTAS[count % N] = nanos - last;
			count++;
		}
		last = nanos;
	}

	public static synchronized void reset() {
		count = 0;
		last = -1;
	}

	/** Mean and 95th percentile frame interval in milliseconds over the frames since reset, and their number. */
	public static synchronized double[] summary() {
		int n = Math.min(count, N);
		if (n == 0) {
			return new double[]{0, 0, 0};
		}
		long[] d = java.util.Arrays.copyOf(DELTAS, n);
		java.util.Arrays.sort(d);
		double sum = 0;
		for (long v : d) {
			sum += v;
		}
		return new double[]{sum / n / 1e6, d[Math.min(n - 1, (int) (n * 0.95))] / 1e6, n};
	}
}
