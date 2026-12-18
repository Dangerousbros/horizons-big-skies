package horizons.wilds.client.render;

import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.renderpearl.api.commands.CommandEncoder;
import com.mojang.renderpearl.api.commands.GpuQueryPool;
import java.util.Arrays;
import java.util.OptionalLong;

/**
 * What Wilds' passes cost each frame: the GPU's time between two timestamps written round them (read a few frames
 * later, when the GPU has them), and the render thread's time spent in them. For the gametest's frame-time numbers
 * and {@code /wilds status}.
 */
public final class PassTimer {
	private static final int RING = 4, KEEP = 2048;
	private static GpuQueryPool pool;
	private static final boolean[] waiting = new boolean[RING];
	private static int slot;
	private static long cpuStart;
	private static final double[] gpu = new double[KEEP], cpu = new double[KEEP];
	private static int gpuN, cpuN;

	private PassTimer() {
	}

	static void begin(CommandEncoder encoder) {
		collect();
		cpuStart = System.nanoTime();
		if (pool == null) {
			pool = RenderSystem.getDevice().createTimestampQueryPool(RING * 2);
		}
		slot = (slot + 1) % RING;
		if (waiting[slot]) {
			return; // the GPU is that far behind: skip timing this frame
		}
		encoder.writeTimestamp(pool, slot * 2);
	}

	static void end(CommandEncoder encoder) {
		if (!waiting[slot] && pool != null) {
			encoder.writeTimestamp(pool, slot * 2 + 1);
			waiting[slot] = true;
		}
		synchronized (PassTimer.class) {
			cpu[cpuN++ % KEEP] = (System.nanoTime() - cpuStart) / 1e6;
		}
	}

	private static void collect() {
		if (pool == null) {
			return;
		}
		for (int i = 0; i < RING; i++) {
			if (!waiting[i]) {
				continue;
			}
			OptionalLong[] t = pool.getValues(i * 2, 2);
			if (t[0].isPresent() && t[1].isPresent()) {
				double ms = (t[1].getAsLong() - t[0].getAsLong()) * (double) RenderSystem.getDevice().getDeviceInfo().timestampPeriod() / 1e6;
				synchronized (PassTimer.class) {
					gpu[gpuN++ % KEEP] = ms;
				}
				waiting[i] = false;
			}
		}
	}

	public static synchronized void reset() {
		gpuN = 0;
		cpuN = 0;
	}

	/** Mean and 95th percentile of the GPU's and the render thread's ms per frame since reset, and the frames. */
	public static synchronized String summary() {
		return String.format(java.util.Locale.ROOT, "GPU mean %.3f ms, p95 %.3f ms over %d frames; render thread mean %.3f ms, p95 %.3f ms over %d frames",
				mean(gpu, gpuN), p95(gpu, gpuN), Math.min(gpuN, KEEP), mean(cpu, cpuN), p95(cpu, cpuN), Math.min(cpuN, KEEP));
	}

	public static synchronized double gpuMean() {
		return mean(gpu, gpuN);
	}

	private static double mean(double[] a, int n) {
		n = Math.min(n, KEEP);
		double s = 0;
		for (int i = 0; i < n; i++) {
			s += a[i];
		}
		return n == 0 ? 0 : s / n;
	}

	private static double p95(double[] a, int n) {
		n = Math.min(n, KEEP);
		if (n == 0) {
			return 0;
		}
		double[] c = Arrays.copyOf(a, n);
		Arrays.sort(c);
		return c[Math.min(n - 1, (int) (n * 0.95))];
	}
}
