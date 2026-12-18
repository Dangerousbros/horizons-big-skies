package horizons.bigskies.sim;

import static horizons.bigskies.sim.Noise.hash;
import static horizons.bigskies.sim.Noise.smooth;
import static horizons.bigskies.sim.Noise.vnoise1;
import static horizons.bigskies.sim.Noise.vnoise2;

/**
 * A weather system: a field of cumulus, a shower, a storm, a front or a deck, with its place, size, age and seed.
 * Ports {@code System} of {@code skies/mod/src/sim.rs} (renamed: {@code java.lang.System} has the name). The wind
 * Rust passes as a {@code (f32, f32)} unit vector is two floats here.
 */
public final class SimSystem {
	public Kind kind;
	public double x;
	public double z;
	/** Radius across the long axis is {@code r * stretch}; {@code angle} turns the long axis (radians, from +x). */
	public float r;
	public float stretch;
	public float angle;
	public float age;
	public float life;
	/** How strong it gets at its peak, 0.7..1.15. */
	public float power;
	/** Cloud base, metres (blocks) up. */
	public float base;
	/** The u32 seed. */
	public int seed;
	/** Its own drift on top of the wind, metres a second. */
	public float vx;
	public float vz;
	/** Seconds to its next lightning strike (storms). */
	public float strikeIn;
	/** The player has been told about it. */
	public boolean told;

	public SimSystem() {}

	public SimSystem(Kind kind, double x, double z, float r, float stretch, float angle, float age, float life, float power,
			float base, int seed, float vx, float vz, float strikeIn, boolean told) {
		this.kind = kind;
		this.x = x;
		this.z = z;
		this.r = r;
		this.stretch = stretch;
		this.angle = angle;
		this.age = age;
		this.life = life;
		this.power = power;
		this.base = base;
		this.seed = seed;
		this.vx = vx;
		this.vz = vz;
		this.strikeIn = strikeIn;
		this.told = told;
	}

	/** A system as a save holds it: {@code strikeIn} 0 and {@code told} false until set. */
	public SimSystem(Kind kind, double x, double z, float r, float stretch, float angle, float age, float life, float power,
			float base, int seed, float vx, float vz) {
		this(kind, x, z, r, stretch, angle, age, life, power, base, seed, vx, vz, 0.0f, false);
	}

	public SimSystem copy() {
		return new SimSystem(kind, x, z, r, stretch, angle, age, life, power, base, seed, vx, vz, strikeIn, told);
	}

	/** 0 when born and when gone, 1 through its prime. */
	public float envelope() {
		float a = age / life;
		return smooth(0.0f, 0.2f, a) * (1.0f - smooth(0.72f, 1.0f, a));
	}

	/** What to call it: a storm by its form. */
	public String label() {
		return kind == Kind.STORM ? stormForm().label() : kind.label();
	}

	/** Eight bits of the seed from {@code at} (a system's own choices: its form, how hard it rains). */
	private int bits(int at) {
		return hash(seed ^ at * 0x9E37_79B9) & 0xff;
	}

	/** The form a storm takes. */
	public StormForm stormForm() {
		return switch (bits(16) % 6) {
			case 0, 1 -> StormForm.CELL;
			case 2, 3 -> StormForm.CLUSTER;
			case 4 -> StormForm.LINE;
			default -> StormForm.PULSE;
		};
	}

	/**
	 * One cell of a cluster (the {@code k}th): its centre (from the system's), radius and strength, as {cx, cz, rk,
	 * ek}. The first sits in the middle; the others round it, {@code spread} of the radius out, {@code size} of the
	 * radius across, {@code stage} the most they fall short of the system's strength.
	 */
	private float[] cell(int k, float spread, float size, float stage, float e) {
		float a = b(k, 0) * (float) (Math.PI * 2.0);
		float d = k == 0 ? 0.0f : r * spread * (0.6f + 0.4f * b(k, 1));
		float rk = r * size * (0.8f + 0.4f * b(k, 2));
		return new float[] {d * RustMath.cos(a), d * RustMath.sin(a), rk, e * (1.0f - stage * b(k, 3))};
	}

	private float b(int k, int n) {
		return (float) bits(100 + k * 8 + n) / 255.0f;
	}

	float reach() {
		return switch (kind) {
			// the anvil runs far downwind
			case STORM -> r * 5.0f;
			// and cirrus far ahead of a front
			case FRONT -> r * stretch * 1.3f + r * 3.0f;
			default -> r * stretch;
		};
	}

	/** Rust's {@code shower} closure in {@link #sample}. */
	private static void shower(Sample s, float u, float e, float wet) {
		float f = 1.0f - smooth(0.25f, 1.0f, u);
		s.cov = RustMath.max(s.cov, RustMath.min(0.95f * e * f, 1.0f));
		s.top = RustMath.max(s.top, s.base + (1500.0f + 2800.0f * e) * (1.0f - 0.6f * smooth(0.0f, 1.0f, u)));
		s.precip = RustMath.max(s.precip, RustMath.min(0.8f * wet * e * (1.0f - smooth(0.1f, 0.5f, u)), 1.0f));
	}

	/** Rust's {@code tower} closure in {@link #sample}. */
	private static void tower(Sample s, float u, float e, float top) {
		float f = 1.0f - smooth(0.4f, 1.0f, u);
		s.cov = RustMath.max(s.cov, RustMath.min(1.25f * e * f, 1.0f));
		float dome = RustMath.sqrt(RustMath.max(1.0f - 0.85f * u * u, 0.0f));
		s.top = RustMath.max(s.top, s.base + (top - s.base) * dome);
		s.precip = RustMath.max(s.precip, RustMath.min(1.1f * e * (1.0f - smooth(0.15f, 0.6f, u)), 1.0f));
		s.storm = RustMath.max(s.storm, RustMath.min(e * (1.0f - smooth(0.1f, 0.7f, u)), 1.0f));
	}

	/** The system above {@code x, z}, given the wind's direction (unit vector). */
	public Sample sample(double x, double z, float windX, float windZ) {
		Sample s = new Sample();
		float e = envelope() * power;
		if (e <= 0.001f) {
			return s;
		}
		float dx = (float) (x - this.x);
		float dz = (float) (z - this.z);
		float sa = RustMath.sin(angle);
		float ca = RustMath.cos(angle);
		float lx = dx * ca + dz * sa;
		float lz = -dx * sa + dz * ca;
		float q1 = lx / (r * stretch);
		float q2 = lz / r;
		float u = RustMath.sqrt(q1 * q1 + q2 * q2);
		// ragged edges, not ellipses
		double sd = (double) (seed & 0xffff);
		float rag = 0.8f + 0.4f * vnoise2((double) dx / ((double) r * 0.6) + sd, (double) dz / ((double) r * 0.6), seed);
		u *= rag;
		s.base = base;
		switch (kind) {
			case FAIR -> {
				float f = 1.0f - smooth(0.3f, 1.0f, u);
				s.cov = 0.62f * e * f;
				s.top = s.base + 400.0f + 1300.0f * e * f;
			}
			case SHOWER -> {
				// how hard it rains: a passing sprinkle to a downpour
				float wet = 0.55f + 0.45f * (float) bits(8) / 255.0f;
				s.top = s.base;
				switch (bits(16) % 3) {
					// a knot of two or three smaller showers
					case 1 -> {
						int cells = 2 + bits(24) % 2;
						for (int k = 0; k < cells; k++) {
							float[] c = cell(k, 0.75f, 0.55f, 0.25f, e);
							float ex = dx - c[0];
							float ez = dz - c[1];
							shower(s, RustMath.sqrt(ex * ex + ez * ez) / c[2] * rag, c[3], wet);
						}
					}
					// a band of showers trailing downwind
					case 2 -> {
						float along = dx * windX + dz * windZ;
						float across = -dx * windZ + dz * windX;
						float a1 = along / (r * 2.4f);
						float a2 = across / (r * 0.7f);
						float ub = RustMath.sqrt(a1 * a1 + a2 * a2);
						float beads = 0.75f + 0.5f * vnoise1((double) along / ((double) r * 0.5), seed);
						shower(s, ub * rag * beads, e, wet);
					}
					default -> shower(s, u, e, wet);
				}
			}
			case STORM -> {
				float top = 6000.0f + 6000.0f * e;
				s.top = s.base;
				StormForm form = stormForm();
				switch (form) {
					// a cluster of towers, each at its own stage: one building, one at its height, one raining out
					case CLUSTER -> {
						int cells = 3 + bits(24) % 2;
						for (int k = 0; k < cells; k++) {
							float[] c = cell(k, 0.6f, 0.5f, 0.4f, e);
							float ex = dx - c[0];
							float ez = dz - c[1];
							float uk = RustMath.sqrt(ex * ex + ez * ez) / c[2] * rag;
							tower(s, uk, c[3], 5000.0f + 6500.0f * c[3]);
						}
					}
					// a squall line: a wall of towers across the wind, heavy rain along its leading edge and lighter rain
					// from the layered cloud trailing behind
					case LINE -> {
						float along = dx * windX + dz * windZ;
						float across = -dx * windZ + dz * windX;
						float l1 = across / (r * 3.2f);
						float l2 = along / (r * 0.6f);
						float ul = RustMath.sqrt(l1 * l1 + l2 * l2);
						float bumps = 0.65f + 0.35f * vnoise1((double) across / ((double) r * 0.45), seed);
						float lineTop = s.base + (top - s.base) * bumps;
						tower(s, ul * rag, e, lineTop);
						float back = along + r * 1.4f;
						float t1 = across / (r * 2.9f);
						float t2 = back / (r * 1.1f);
						float ut = RustMath.sqrt(t1 * t1 + t2 * t2) * rag;
						float ft = 1.0f - smooth(0.4f, 1.0f, ut);
						s.cov = RustMath.max(s.cov, 0.95f * e * ft);
						s.top = RustMath.max(s.top, s.base + 2200.0f * e * ft);
						s.precip = RustMath.max(s.precip, 0.4f * e * (1.0f - smooth(0.2f, 0.8f, ut)));
						s.layered = RustMath.max(s.layered, 0.7f * ft * (1.0f - smooth(0.3f, 0.9f, ul)));
					}
					// a lone pulse storm: small and tall
					case PULSE -> tower(s, u * 1.5f, e, top + 1500.0f);
					case CELL -> tower(s, u, e, top);
				}
				// the anvil: spread downwind at the top of the tower (along a squall line, the whole line's)
				float wide = form == StormForm.LINE ? 3.4f : 1.8f;
				float ax = dx - windX * r * 1.1f;
				float az = dz - windZ * r * 1.1f;
				float along = ax * windX + az * windZ;
				float across = -ax * windZ + az * windX;
				float a1 = along / (r * 2.8f);
				float a2 = across / (r * wide);
				float ua = RustMath.sqrt(a1 * a1 + a2 * a2);
				// (an anvil has a fairly sharp edge)
				s.high = 0.95f * smooth(0.35f, 0.8f, e) * (1.0f - smooth(0.6f, 1.0f, ua));
				// (low enough that the tower's flared head runs into it)
				s.highY = top - 1800.0f;
			}
			case FRONT -> {
				float f = 1.0f - smooth(0.45f, 1.0f, u);
				s.cov = RustMath.min(1.05f * e * f, 1.0f);
				s.top = s.base + 2500.0f + 2000.0f * e * f;
				s.precip = RustMath.min(0.65f * e * (1.0f - smooth(0.15f, 0.7f, u)), 1.0f);
				s.layered = 0.85f;
				// a sheet of cirrostratus runs ahead of it
				float ahead = r * 2.6f;
				float ax = dx - windX * ahead;
				float az = dz - windZ * ahead;
				float lx2 = ax * ca + az * sa;
				float lz2 = -ax * sa + az * ca;
				float h1 = lx2 / (r * stretch * 1.2f);
				float h2 = lz2 / (r * 2.4f);
				float uh = RustMath.sqrt(h1 * h1 + h2 * h2);
				s.high = 0.75f * e * (1.0f - smooth(0.3f, 1.0f, uh));
				s.highY = 8500.0f;
			}
			case DECK -> {
				float f = 1.0f - smooth(0.5f, 1.0f, u);
				s.cov = RustMath.min(0.97f * e * f, 1.0f);
				s.top = s.base + 350.0f + 450.0f * e;
				s.precip = 0.12f * e * (1.0f - smooth(0.0f, 0.5f, u));
				s.layered = 1.0f;
			}
		}
		return s;
	}
}
