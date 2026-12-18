package horizons.wilds;

/**
 * The wind maths in Java, line for line the same as {@code assets/wilds/shaders/include/wind.glsl} (which runs on
 * the GPU), so the headless check can test what the shader does: feet stay rooted, tops lean downwind with the
 * strength, gusts travel downwind, two-block plants and leaf blocks stay joined.
 *
 * <p>Ported from Horizon Wilds ({@code mod/api/src/wind.rs} and {@code mod/api/data/flora.wgsl}).
 */
public final class WindMath {
	/** The noise repeats over this along the wind, so the gusts' travel can wrap without a seam. */
	public static final float TRAVEL_WRAP = 7920.0f;
	public static final int PERIOD_A = 720;
	public static final int PERIOD_B = 1760;
	/** Places are taken modulo this so the field stays precise far out. */
	public static final int PLACE_WRAP = 1024;
	/** The furthest a plant's top leans, in blocks, per block of height. */
	public static final float MAX_REACH = 0.62f;

	/** Kinds, bits 3-5 of Sodium's material byte. */
	public static final int KIND_NONE = 0;
	public static final int KIND_PLANT = 1;
	public static final int KIND_TALL_LOWER = 2;
	public static final int KIND_TALL_UPPER = 3;
	public static final int KIND_LEAVES = 4;

	private WindMath() {
	}

	/** How fast a gust travels, blocks a second, for the wind's strength (0 calm to 1 a gale). */
	public static float gustSpeed(float strength) {
		return 2.0f + 16.0f * clamp(strength, 0.0f, 1.0f);
	}

	static float hash2(int x, int y) {
		int h = (x * 0x8DA6B343) ^ (y * 0xD8163841) ^ 0x2C1B3C6D;
		h ^= h >>> 13;
		h *= 0x5bd1e995;
		h ^= h >>> 15;
		return (h & 0xFFFF) / 65535.0f;
	}

	static float vnoise(float px, float py, int period) {
		float fx = (float) Math.floor(px), fy = (float) Math.floor(py);
		float tx = px - fx, ty = py - fy;
		float sx = tx * tx * (3.0f - 2.0f * tx), sy = ty * ty * (3.0f - 2.0f * ty);
		int ix = (int) fx, iy = (int) fy;
		int x0 = Math.floorMod(ix, period), x1 = Math.floorMod(ix + 1, period);
		float a = mix(hash2(x0, iy), hash2(x1, iy), sx);
		float b = mix(hash2(x0, iy + 1), hash2(x1, iy + 1), sx);
		return mix(a, b, sy);
	}

	/** The gust at place (x, z), 0 the lull between to 1 the heart of one. */
	public static float gust(float px, float pz, float dirX, float dirZ, float travel, float seconds) {
		float along = px * dirX + pz * dirZ - travel;
		float across = -px * dirZ + pz * dirX;
		float a = vnoise(along / 11.0f, across / 17.0f + seconds * 0.12f, PERIOD_A);
		float b = vnoise(along / 4.5f + 37.0f, across / 6.0f - seconds * 0.13f, PERIOD_B);
		return smoothstep(0.34f, 0.76f, 0.68f * a + 0.32f * b);
	}

	/** How out of the wind a plant is by the sky's light at it (0 to 15): wind.glsl's {@code wilds_open}. */
	public static float open(float sky) {
		return smoothstep(5.0f, 11.0f, sky);
	}

	static float stiffness(int stiff) {
		return stiff == 0 ? 1.0f : (stiff == 1 ? 0.8f : (stiff == 2 ? 0.5f : 0.3f));
	}

	/**
	 * The air as the shader sees it (the uniforms), and as everything visible reads it (wind.rs {@code Air}): the way it
	 * blows (x, z, a unit vector), how hard (0 still, 1 a gale), the gust of the moment over the whole place (0 to 1,
	 * env.rs {@code wind}'s), how far the gusts have travelled (blocks, {@link #TRAVEL_WRAP}), and seconds (the frame's
	 * clock: the gusts change shape slowly as they go).
	 */
	public record Air(float dirX, float dirZ, float strength, float gust, float travel, float seconds, float swayPhase, float flutterPhase) {
		/**
		 * The air with its sway's and flutter's phases as a steady wind would have them by {@code seconds} (each rate
		 * times the clock). A wind whose strength changes needs them run up as it goes instead ({@link Wind}): the
		 * clock times a changing rate spins the plants.
		 */
		public Air(float dirX, float dirZ, float strength, float gust, float travel, float seconds) {
			this(dirX, dirZ, strength, gust, travel, seconds, seconds * swayRate(strength), seconds * flutterRate(strength));
		}

		/**
		 * The air from the place (wind.rs {@code Air::of}): Big Skies' wind ({@code env.wind}, {@code env.windSpeed})
		 * when {@code sky} is said, else the game's own weather; the travel and the clock at 0 ({@link #at}).
		 */
		public static Air of(horizons.wilds.env.Env env, boolean sky) {
			return new Air(env.wind[0], env.wind[1], Wind.strength(env, sky), env.gust, 0.0f, 0.0f);
		}

		/** This air with the gusts' travel and the clock set (wind.rs sets {@code air.travel}, {@code air.seconds}). */
		public Air at(float travel, float seconds) {
			return new Air(dirX, dirZ, strength, gust, travel, seconds);
		}

		/** The way it blows, {x, z}. */
		public float[] dir() {
			return new float[] {dirX, dirZ};
		}

		/** The gust here (world x z, blocks), 0 (the lull between) to 1 (the heart of one). */
		public float gustAt(double x, double z) {
			float px = (float) floorMod(x, PLACE_WRAP), pz = (float) floorMod(z, PLACE_WRAP);
			return WindMath.gust(px, pz, dirX, dirZ, travel, seconds);
		}

		/**
		 * The air's velocity here, blocks a second {x, y, z}: downwind at the wind's speed, stronger in a gust, with
		 * the lift a gust gives as it arrives.
		 */
		public float[] velocityAt(double x, double y, double z) {
			float g = gustAt(x, z);
			// (a gust's front lifts: the field a little upwind is weaker than here)
			float back = gustAt(x - (double) dirX * 3.0, z - (double) dirZ * 3.0);
			// (light airs barely carry anything: what falls in them falls nearly straight)
			float s = strength * smoothstep(0.04f, 0.25f, strength);
			float speed = 18.0f * s * (0.45f + 0.75f * g) * (0.8f + 0.4f * gust);
			// (and inside a gust the air tumbles: it lifts more than it presses down)
			float lift = Math.max(g - back, 0.0f) * 3.5f * s
					+ s * g * (0.25f + 0.6f * (float) Math.sin(seconds * 1.7f + (float) y * 0.6f + (float) (x + z) * 0.3f));
			return new float[] {dirX * speed, lift, dirZ * speed};
		}
	}

	private static double floorMod(double a, double b) {
		double r = a % b;
		return r < 0.0 ? r + b : r;
	}

	/**
	 * The field itself (wind.rs {@code gust_field}, wind.wgsl's): {@code p} a place {x, z} (wrapped by
	 * {@link #PLACE_WRAP}), {@code dir} the wind's way {x, z}.
	 */
	public static float gustField(float[] p, float[] dir, float travel, float seconds) {
		return gust(p[0], p[1], dir[0], dir[1], travel, seconds);
	}

	/**
	 * How far a vertex moves, in blocks, into {@code out}: wind.glsl's {@code wilds_sway}. {@code world} is the
	 * vertex's place (x and z wrapped by 1024), {@code top} 1 for the top of a plant's sprite and 0 for its foot.
	 */
	/** flora.wgsl's rates: the sway's (cycles a second) and the flutter's (radians a second) at {@code strength}. */
	public static float swayRate(float strength) {
		return 1.1f + 1.6f * strength;
	}

	public static float flutterRate(float strength) {
		return 4.5f + 9.0f * strength;
	}

	/**
	 * The leaves' trembling phase (flora.wgsl: the clock times 2 + 6 strength) from the other two: that rate is
	 * exactly -10/3 of the sway's plus 34/27 of the flutter's, so it is the same mix of their phases (wind.glsl too).
	 */
	public static final float LEAF_OF_SWAY = -10.0f / 3.0f, LEAF_OF_FLUTTER = 34.0f / 27.0f;

	public static float leafPhase(float swayPhase, float flutterPhase) {
		return LEAF_OF_SWAY * swayPhase + LEAF_OF_FLUTTER * flutterPhase;
	}

	public static void sway(float wx, float wy, float wz, int kind, int stiff, float top, Air air, float[] out) {
		float dirX = air.dirX(), dirZ = air.dirZ(), strength = air.strength(), seconds = air.seconds();
		float g = gust(wx, wz, dirX, dirZ, air.travel(), seconds);
		float amp = stiffness(stiff);

		if (kind == KIND_LEAVES) {
			float n = vnoise(wx * 0.37f + wy * 0.21f, wz * 0.37f + wy * 0.21f, 65536);
			float shake = (0.012f + 0.045f * strength * (0.5f + g)) * amp;
			float ph = wx * 1.3f + wy * 0.9f + wz * 1.7f + n * 6.2832f;
			float leanX = dirX * 0.04f * strength * (0.5f + g) * amp, leanZ = dirZ * 0.04f * strength * (0.5f + g) * amp;
			float q = leafPhase(air.swayPhase(), air.flutterPhase());
			out[0] = sin(q + ph) * shake + leanX;
			out[1] = 0.5f * sin(q * 1.3f + ph * 1.7f) * shake;
			out[2] = cos(q * 0.9f + ph * 1.1f) * shake + leanZ;
			return;
		}

		float t, height;
		if (kind == KIND_TALL_LOWER) {
			t = 0.5f * top;
			height = 1.6f;
		} else if (kind == KIND_TALL_UPPER) {
			t = 0.5f + 0.5f * top;
			height = 1.6f;
		} else {
			t = top;
			height = 1.0f;
		}
		if (kind == KIND_NONE || t <= 0.0f) {
			out[0] = out[1] = out[2] = 0.0f;
			return;
		}

		float n = vnoise(wx * 0.73f + 0.5f, wz * 0.73f + 0.5f, 65536);
		float mean = 0.42f * (float) Math.pow(strength, 1.1) * (0.8f + 0.4f * air.gust());
		float lean = mean * (0.65f + 0.7f * g) + 0.07f * strength * g;
		float sway = (0.02f + 0.07f * strength) * (0.6f + 0.6f * g)
				* sin(air.swayPhase() * 6.2832f * (0.85f + 0.3f * n) + n * 40.0f - (wx * dirX + wz * dirZ) * 0.35f);
		float flutter = (0.006f + 0.05f * strength * (0.4f + 0.8f * g)) * sin(air.flutterPhase() * (0.8f + 0.4f * n) + n * 97.0f);
		float acrossAmt = 0.4f * flutter + 0.25f * sway * strength * sin(seconds * 0.9f + n * 13.0f);
		float still = 1.0f - smoothstep(0.0f, 0.3f, strength);
		float idleX = sin(seconds * 0.73f + n * 21.0f) * 0.03f * still;
		float idleZ = cos(seconds * 0.57f + n * 34.0f) * 0.03f * still;
		float bx = dirX * (lean + sway + flutter) + -dirZ * acrossAmt + idleX;
		float bz = dirZ * (lean + sway + flutter) + dirX * acrossAmt + idleZ;
		float reach = (float) Math.sqrt(bx * bx + bz * bz);
		float k = Math.min(reach, MAX_REACH) / Math.max(reach, 0.0001f);
		bx *= k;
		bz *= k;
		float over = Math.min(reach, MAX_REACH);
		float curve = (float) Math.pow(t, 1.6) * amp;
		out[0] = bx * curve * height;
		out[1] = -0.5f * over * over * t * curve * height;
		out[2] = bz * curve * height;
	}

	public static float smoothstep(float e0, float e1, float x) {
		float t = clamp((x - e0) / (e1 - e0), 0.0f, 1.0f);
		return t * t * (3.0f - 2.0f * t);
	}

	static float clamp(float x, float lo, float hi) {
		return Math.max(lo, Math.min(hi, x));
	}

	static float mix(float a, float b, float t) {
		return a + (b - a) * t;
	}

	private static float sin(float x) {
		return (float) Math.sin(x);
	}

	private static float cos(float x) {
		return (float) Math.cos(x);
	}
}
