package horizons.bigskies.sim;

/**
 * Small deterministic randomness: a seeded generator, integer hashes and smooth value noise; and the clouds' noise
 * volume. Ports {@code skies/mod/src/noise.rs}, operation for operation (u32 as {@code int} with unsigned shifts,
 * f32 as {@code float}, f64 as {@code double}).
 */
public final class Noise {
	private Noise() {}

	/** The side of the cloud-noise volume, in voxels. */
	public static final int VOL = 32;

	/** A xorshift32 generator (Rust's {@code Rng(pub u32)}; {@code state} is the u32). */
	public static final class Rng {
		public int state;

		public Rng(int state) {
			this.state = state;
		}

		public int next() {
			// xorshift32
			int x = state;
			x ^= x << 13;
			x ^= x >>> 17;
			x ^= x << 5;
			state = x;
			return x;
		}

		/** 0..1 */
		public float f() {
			return (next() >>> 8) / 16_777_216.0f;
		}

		public float range(float a, float b) {
			return a + (b - a) * f();
		}
	}

	public static int hash(int x) {
		x ^= x >>> 16;
		x *= 0x7feb_352d;
		x ^= x >>> 15;
		x *= 0x846c_a68b;
		x ^= x >>> 16;
		return x;
	}

	private static float hash2(int i, int j, int seed) {
		int h = hash(i * 0x9E37_79B1 ^ hash(j ^ seed * 0x85EB_CA77));
		return (h >>> 8) / 16_777_216.0f;
	}

	private static float fade(float t) {
		return t * t * (3.0f - 2.0f * t);
	}

	/** Value noise in 0..1 with unit cells. */
	public static float vnoise2(double x, double z, int seed) {
		double fx = Math.floor(x);
		double fz = Math.floor(z);
		int i = (int) fx;
		int j = (int) fz;
		float tx = fade((float) (x - fx));
		float tz = fade((float) (z - fz));
		float a = hash2(i, j, seed);
		float b = hash2(i + 1, j, seed);
		float c = hash2(i, j + 1, seed);
		float d = hash2(i + 1, j + 1, seed);
		float ab = a + (b - a) * tx;
		float cd = c + (d - c) * tx;
		return ab + (cd - ab) * tz;
	}

	public static float vnoise1(double t, int seed) {
		return vnoise2(t, 0.5, seed);
	}

	public static float smooth(float a, float b, float x) {
		float t = RustMath.clamp((x - a) / (b - a), 0.0f, 1.0f);
		return t * t * (3.0f - 2.0f * t);
	}

	private static int hash3(int i, int j, int k, int seed) {
		return hash(i * 0x9E37_79B1 ^ hash(j * 0x85EB_CA77 ^ hash(k ^ seed)));
	}

	private static float unit(int h) {
		return (h >>> 8) / 16_777_216.0f;
	}

	private static final float[][] GRAD = {
		{1.0f, 1.0f, 0.0f}, {-1.0f, 1.0f, 0.0f}, {1.0f, -1.0f, 0.0f}, {-1.0f, -1.0f, 0.0f},
		{1.0f, 0.0f, 1.0f}, {-1.0f, 0.0f, 1.0f}, {1.0f, 0.0f, -1.0f}, {-1.0f, 0.0f, -1.0f},
		{0.0f, 1.0f, 1.0f}, {0.0f, -1.0f, 1.0f}, {0.0f, 1.0f, -1.0f}, {0.0f, -1.0f, -1.0f},
	};

	private static float quintic(float t) {
		return t * t * t * (t * (t * 6.0f - 15.0f) + 10.0f);
	}

	private static float lerp(float a, float b, float t) {
		return a + (b - a) * t;
	}

	/** Gradient noise, about -1..1, repeating every {@code period} units. */
	static float perlin(float[] p, int period, int seed) {
		int[] i = {(int) RustMath.floor(p[0]), (int) RustMath.floor(p[1]), (int) RustMath.floor(p[2])};
		float[] f = {p[0] - (float) i[0], p[1] - (float) i[1], p[2] - (float) i[2]};
		float[] u = {quintic(f[0]), quintic(f[1]), quintic(f[2])};
		float x00 = lerp(corner(i, f, 0, 0, 0, period, seed), corner(i, f, 1, 0, 0, period, seed), u[0]);
		float x10 = lerp(corner(i, f, 0, 1, 0, period, seed), corner(i, f, 1, 1, 0, period, seed), u[0]);
		float x01 = lerp(corner(i, f, 0, 0, 1, period, seed), corner(i, f, 1, 0, 1, period, seed), u[0]);
		float x11 = lerp(corner(i, f, 0, 1, 1, period, seed), corner(i, f, 1, 1, 1, period, seed), u[0]);
		return lerp(lerp(x00, x10, u[1]), lerp(x01, x11, u[1]), u[2]);
	}

	private static float corner(int[] i, float[] f, int dx, int dy, int dz, int period, int seed) {
		float[] g = GRAD[Integer.remainderUnsigned(
				hash3(Math.floorMod(i[0] + dx, period), Math.floorMod(i[1] + dy, period), Math.floorMod(i[2] + dz, period), seed), 12)];
		return g[0] * (f[0] - (float) dx) + g[1] * (f[1] - (float) dy) + g[2] * (f[2] - (float) dz);
	}

	/** Cellular noise, inverted (1 at the feature points, falling to 0 between them), {@code cells} cells to the volume. */
	static float worley(float[] v, int cells, int seed) {
		float[] p = new float[3];
		int[] c = new int[3];
		for (int k = 0; k < 3; k++) {
			p[k] = v[k] / (float) VOL * (float) cells;
			c[k] = (int) RustMath.floor(p[k]);
		}
		float best = 9.0f;
		for (int dz = -1; dz <= 1; dz++) {
			for (int dy = -1; dy <= 1; dy++) {
				for (int dx = -1; dx <= 1; dx++) {
					int n0 = c[0] + dx;
					int n1 = c[1] + dy;
					int n2 = c[2] + dz;
					int h = hash3(Math.floorMod(n0, cells), Math.floorMod(n1, cells), Math.floorMod(n2, cells), seed);
					float fp0 = (float) n0 + unit(h);
					float fp1 = (float) n1 + unit(hash(h ^ 0x68e3_1da4));
					float fp2 = (float) n2 + unit(hash(h ^ 0xb529_7a4d));
					float e0 = fp0 - p[0];
					float e1 = fp1 - p[1];
					float e2 = fp2 - p[2];
					float d = e0 * e0 + e1 * e1 + e2 * e2;
					best = RustMath.min(best, d);
				}
			}
		}
		return RustMath.clamp(1.0f - RustMath.sqrt(best), 0.0f, 1.0f);
	}

	/**
	 * The clouds' noise: a volume of VOL^3 voxels that repeats seamlessly in every direction, four channels a voxel
	 * packed into a word: Perlin-Worley (the shapes of cloud masses), and Worley at three frequencies (the billows that
	 * erode them). After the cloud textures of Schneider's "The real-time volumetric cloudscapes of Horizon: Zero Dawn"
	 * (SIGGRAPH 2015). The words are u32s, as {@code int}s.
	 */
	public static int[] volume(int seed) {
		int n = VOL;
		float[][] ch = new float[n * n * n][];
		for (int z = 0; z < n; z++) {
			for (int y = 0; y < n; y++) {
				for (int x = 0; x < n; x++) {
					float[] v = {(float) x + 0.5f, (float) y + 0.5f, (float) z + 0.5f};
					float fbm = perlin(pp(v, n, 4), 4, seed) * 0.6f + perlin(pp(v, n, 8), 8, seed ^ 1) * 0.28f
							+ perlin(pp(v, n, 16), 16, seed ^ 2) * 0.12f;
					float perl = RustMath.clamp(fbm * 0.9f + 0.5f, 0.0f, 1.0f);
					float w4 = worley(v, 4, seed ^ 11);
					float w8 = worley(v, 8, seed ^ 12);
					float w16 = worley(v, 16, seed ^ 13);
					float wf = w4 * 0.625f + w8 * 0.25f + w16 * 0.125f;
					// Perlin, pinched in to the Worley cells, so the masses come out billowy rather than smeared
					float pw = RustMath.clamp((perl - (1.0f - wf)) / RustMath.max(wf, 0.05f) * 0.5f + perl * 0.5f, 0.0f, 1.0f);
					ch[(z * n + y) * n + x] = new float[] {pw, wf, w8 * 0.75f + w16 * 0.25f, w16};
				}
			}
		}
		// stretch each channel over the whole byte
		float[] lo = {Float.MAX_VALUE, Float.MAX_VALUE, Float.MAX_VALUE, Float.MAX_VALUE};
		float[] hi = {-Float.MAX_VALUE, -Float.MAX_VALUE, -Float.MAX_VALUE, -Float.MAX_VALUE};
		for (float[] c : ch) {
			for (int k = 0; k < 4; k++) {
				lo[k] = RustMath.min(lo[k], c[k]);
				hi[k] = RustMath.max(hi[k], c[k]);
			}
		}
		int[] out = new int[ch.length];
		for (int q = 0; q < ch.length; q++) {
			float[] c = ch[q];
			int w = 0;
			for (int k = 0; k < 4; k++) {
				float t = (c[k] - lo[k]) / RustMath.max(hi[k] - lo[k], 1e-6f);
				int b = RustMath.asU32(t * 255.0f + 0.5f);
				w |= (Integer.compareUnsigned(b, 255) < 0 ? b : 255) << (8 * k);
			}
			out[q] = w;
		}
		return out;
	}

	private static float[] pp(float[] v, int n, int period) {
		return new float[] {v[0] / (float) n * (float) period, v[1] / (float) n * (float) period, v[2] / (float) n * (float) period};
	}
}
