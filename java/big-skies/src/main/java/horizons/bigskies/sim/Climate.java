package horizons.bigskies.sim;

/**
 * The climate under the sky, from the world's biomes ({@code world.read-climate}): a grid of CLIMATE_N cells a side
 * round the origin (its north-west corner); empty until the world has answered. Ports {@code Climate} of
 * {@code skies/mod/src/sim.rs}.
 *
 * <p>Rust's {@code origin: (f64, f64)} is {@link #originX}, {@link #originZ}; {@code cells: Vec<[f32; 3]>} is
 * {@link #cells} (an empty array for an empty Vec); {@code land: Vec<Option<Land>>} is {@link #land}, null entries for
 * None. Rust's {@code Option} results are null here; tuples are the small records {@link Lift} and {@link Centre}.
 */
public final class Climate {
	public double originX;
	public double originZ;
	/**
	 * Per cell: the air's temperature (vanilla's biome temperature, of the lowland round it), how wet the land is
	 * (0..1), and how much of it is sea (0..1).
	 */
	public float[][] cells = new float[0][];
	/** Per cell, where the pack's terrain mod has read it (land.rs): its ground and snow line. Empty otherwise. */
	public Land[] land = new Land[0];

	/** Rust's {@code Climate::default()}: no climate yet. */
	public Climate() {}

	public Climate(double originX, double originZ, float[][] cells, Land[] land) {
		this.originX = originX;
		this.originZ = originZ;
		this.cells = cells;
		this.land = land;
	}

	/** How the land lifts the air, and the high ground there (Rust's {@code (f32, f32)}). */
	public record Lift(float lift, float high) {}

	/** The middle of the grid (Rust's {@code (f64, f64)}). */
	public record Centre(double x, double z) {}

	/** Biomes that are cold for their height, not their air: peaks and high slopes. The air over them is the lowland's. */
	private static boolean alpine(String name) {
		for (String k : new String[] {"peaks", "slopes", "grove", "meadow", "windswept"}) {
			if (name.contains(k)) {
				return true;
			}
		}
		return false;
	}

	/**
	 * The climate from the world's answer: {@code names}, {@code temperatures} and {@code downfalls} per biome met, and
	 * each column's biome (cells in rows, north to south). A column's biome is Rust's {@code Option<u16>}: an index
	 * 0..65535, or null for None. Rust's {@code origin} is {@code originX, originZ}.
	 */
	public static Climate fromAnswer(double originX, double originZ, java.util.List<String> names, float[] temperatures,
			float[] downfalls, Integer[] columns) {
		int n = Sim.CLIMATE_N;
		int known = 0;
		// (temperature, or none for alpine land or the unknown; wetness; sea)
		boolean[] hasT = new boolean[n * n];
		float[] rawT = new float[n * n];
		float[] rawWet = new float[n * n];
		float[] rawSea = new float[n * n];
		for (int i = 0; i < n * n; i++) {
			Integer col = i < columns.length ? columns[i] : null;
			if (col == null) {
				rawWet[i] = 0.5f;
				rawSea[i] = 0.0f;
				continue;
			}
			int b = col & 0xffff;
			known += 1;
			String name = b < names.size() ? names.get(b) : "";
			float t = b < temperatures.length ? temperatures[b] : 0.7f;
			float sea = name.contains("ocean") ? 1.0f : 0.0f;
			// the sea's own air is moist, whatever its biome's downfall
			float wet = sea > 0.0f ? 0.75f : RustMath.clamp(b < downfalls.length ? downfalls[b] : 0.5f, 0.0f, 1.0f);
			if (!alpine(name)) {
				hasT[i] = true;
				rawT[i] = RustMath.clamp(t, -1.0f, 2.0f);
			}
			rawWet[i] = wet;
			rawSea[i] = sea;
		}
		if (known == 0) {
			return new Climate();
		}
		// smoothed over the cells round each (about 10 km), the alpine ones taking the lowland's air
		float[][] cells = new float[n * n][];
		for (int j = 0; j < n; j++) {
			for (int i = 0; i < n; i++) {
				float ts = 0.0f;
				float tw = 0.0f;
				float ws = 0.0f;
				float ss = 0.0f;
				float w = 0.0f;
				for (int dj = -2; dj <= 2; dj++) {
					for (int di = -2; di <= 2; di++) {
						int a = i + di;
						int b = j + dj;
						if (a < 0 || b < 0 || a >= n || b >= n) {
							continue;
						}
						int r = b * n + a;
						float k = 1.0f / (1.0f + (float) (di * di + dj * dj));
						if (hasT[r]) {
							ts += rawT[r] * k;
							tw += k;
						}
						ws += rawWet[r] * k;
						ss += rawSea[r] * k;
						w += k;
					}
				}
				cells[j * n + i] = new float[] {tw > 0.0f ? ts / tw : 0.6f, ws / w, ss / w};
			}
		}
		return new Climate(originX, originZ, cells, new Land[0]);
	}

	/** The climate at {@code x, z} (blended between cells) as {temperature, wetness, sea}, if the world has said; else null. */
	public float[] at(double x, double z) {
		if (cells.length == 0) {
			return null;
		}
		double n = Sim.CLIMATE_N;
		double gx = RustMath.clamp((x - originX) / Sim.CLIMATE_CELL - 0.5, 0.0, n - 1.001);
		double gz = RustMath.clamp((z - originZ) / Sim.CLIMATE_CELL - 0.5, 0.0, n - 1.001);
		int i = (int) RustMath.asUsize(Math.floor(gx));
		int j = (int) RustMath.asUsize(Math.floor(gz));
		float fx = (float) (gx - (double) i);
		float fz = (float) (gz - (double) j);
		float[] a = cells[j * Sim.CLIMATE_N + i];
		float[] b = cells[j * Sim.CLIMATE_N + i + 1];
		float[] c0 = cells[(j + 1) * Sim.CLIMATE_N + i];
		float[] d = cells[(j + 1) * Sim.CLIMATE_N + i + 1];
		float[] out = new float[3];
		for (int k = 0; k < 3; k++) {
			float top = a[k] + (b[k] - a[k]) * fx;
			float bot = c0[k] + (d[k] - c0[k]) * fx;
			out[k] = top + (bot - top) * fz;
		}
		return out;
	}

	/** The land at {@code x, z} (blended between cells), where the terrain mod has read all four cells round it; else null. */
	public Land landAt(double x, double z) {
		if (land.length == 0) {
			return null;
		}
		double n = Sim.CLIMATE_N;
		double gx = RustMath.clamp((x - originX) / Sim.CLIMATE_CELL - 0.5, 0.0, n - 1.001);
		double gz = RustMath.clamp((z - originZ) / Sim.CLIMATE_CELL - 0.5, 0.0, n - 1.001);
		int i = (int) RustMath.asUsize(Math.floor(gx));
		int j = (int) RustMath.asUsize(Math.floor(gz));
		float fx = (float) (gx - (double) i);
		float fz = (float) (gz - (double) j);
		Land a = land[j * Sim.CLIMATE_N + i];
		if (a == null) {
			return null;
		}
		Land b = land[j * Sim.CLIMATE_N + i + 1];
		if (b == null) {
			return null;
		}
		Land c0 = land[(j + 1) * Sim.CLIMATE_N + i];
		if (c0 == null) {
			return null;
		}
		Land d = land[(j + 1) * Sim.CLIMATE_N + i + 1];
		if (d == null) {
			return null;
		}
		return new Land(
				mix(a.mean(), b.mean(), c0.mean(), d.mean(), fx, fz),
				mix(a.high(), b.high(), c0.high(), d.high(), fx, fz),
				mix(a.snowLine(), b.snowLine(), c0.snowLine(), d.snowLine(), fx, fz),
				mix(a.arid(), b.arid(), c0.arid(), d.arid(), fx, fz));
	}

	private static float mix(float a, float b, float c0, float d, float fx, float fz) {
		float top = a + (b - a) * fx;
		float bot = c0 + (d - c0) * fx;
		return top + (bot - top) * fz;
	}

	/**
	 * How the land lifts the air at {@code x, z} blowing toward the wind {@code (windX, windZ)} (a unit vector): over 0
	 * where it climbs a windward slope (to 1 for a rise of about 150 blocks over 3 km), under 0 where it sinks into the
	 * lee; and the high ground there (y). Null without the land.
	 */
	public Lift lift(double x, double z, float windX, float windZ) {
		Land here = landAt(x, z);
		if (here == null) {
			return null;
		}
		double reach = 3000.0;
		Land up = landAt(x - (double) windX * reach, z - (double) windZ * reach);
		if (up == null) {
			return null;
		}
		return new Lift(RustMath.clamp((here.mean() - up.mean()) / 150.0f, -1.0f, 1.0f), here.high());
	}

	/** The middle of the grid: where it was asked for; null when there is no climate. */
	public Centre centre() {
		double half = Sim.CLIMATE_CELL * (double) Sim.CLIMATE_N / 2.0;
		return cells.length != 0 ? new Centre(originX + half, originZ + half) : null;
	}
}
