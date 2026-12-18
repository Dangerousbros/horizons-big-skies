package horizons.bigskies.sim;

import static horizons.bigskies.sim.Noise.hash;
import static horizons.bigskies.sim.Noise.smooth;
import static horizons.bigskies.sim.Noise.vnoise1;
import static horizons.bigskies.sim.Noise.vnoise2;

import java.util.ArrayList;
import java.util.List;

/**
 * The weather: systems (fair-weather cumulus fields, showers, thunderstorms, rain fronts and stratocumulus decks) that
 * are born, drift with the wind and die across the world round the player, and the grid of cells the shader draws them
 * from. Ports {@code Sim} and the free functions and constants of {@code skies/mod/src/sim.rs}, operation for operation,
 * so the same seed gives the same weather bit for bit (checked by {@code SimCheck} against the Rust).
 *
 * <p>Everything is at the real world's scale, one block a metre: cumulus bases near a kilometre up, thunderstorms
 * towering ten kilometres with anvils spreading for tens more, fronts a hundred kilometres long. Every system has a
 * place, so a storm can rumble twenty kilometres away while the sun shines here. Each in-game day has a character
 * ({@link Regime}) that follows from the day before; the ground's biomes ({@link Climate}) shape the air over them.
 *
 * <p>Rust's tuples: {@code regimes()} gives the record {@link Regimes}; the pairs of floats ({@code wind()},
 * {@code wind_fix}, {@code wind_dir()}, {@code air()}, {@code background()}) are two-element {@code float[]}s in Rust's
 * order; {@code drift: (f64, f64)} is {@link #driftX}, {@link #driftZ}. Rust's {@code Option}s are null. u32 values
 * ({@link #seed}, the rng's state, the raster's words) are {@code int}s.
 */
public final class Sim {
	/** A grid cell's width in metres, and the grid's width in cells: 128 x 512 m, 65 km across. */
	public static final float CELL = 512.0f;
	public static final int G = 128;
	/** Four words a cell. */
	public static final int WORDS = G * G * 4;
	/** After the grid: a summary of the sky beyond it (TAIL words), then the clouds' noise volume. */
	public static final int TAIL = 16;
	public static final int NOISE_AT = WORDS + TAIL;
	/** Then the waterfalls round the player (falls.rs). */
	public static final int FALLS_AT = NOISE_AT + Noise.VOL * Noise.VOL * Noise.VOL;
	/** The waterfalls' words (falls.rs {@code WORDS}: a count and three spare words, then eight words a fall, eight at most). */
	public static final int FALLS_WORDS = 4 + 8 * 8;
	/**
	 * Then what keeps the rain off round the player (lib.rs's {@code look_for_cover}): the map's corner x and z, whether
	 * it is filled, a spare word, and COVER_N x COVER_N heights (i32): rain falls down to each column's height on the
	 * motion-blocking heightmap, i32::MIN where unknown.
	 */
	public static final int COVER_AT = FALLS_AT + FALLS_WORDS;
	public static final int COVER_N = 64;
	/** Then the valley floors round the player (land.rs; zeros otherwise): a head of eight words, then a word a cell of a 64 x 64 grid. */
	public static final int FLOORS_AT = COVER_AT + 4 + COVER_N * COVER_N;
	public static final int FLOORS_WORDS = 8 + 64 * 64;
	/** Then the geothermal vents (land.rs): a count and three spare words, then eight floats each, sixteen at most. */
	public static final int VENTS_AT = FLOORS_AT + FLOORS_WORDS;
	public static final int VENTS_WORDS = 4 + 16 * 8;
	public static final int DATA = VENTS_AT + VENTS_WORDS;

	/** Thunder is heard within this many metres (lib.rs {@code THUNDER_RANGE}). */
	public static final double THUNDER_RANGE = 12_000.0;

	/** Systems further than this from the player are dropped; new ones are born between the two spawn radii. */
	private static final double KEEP = 50_000.0;
	private static final double SPAWN_MIN = 9_000.0;
	private static final double SPAWN_MAX = 34_000.0;
	/** Storms are born nearer than other systems, within sight. */
	private static final double STORM_SPAWN_MAX = 22_000.0;
	/** Showers build nearer too: a shower born within a few kilometres may grow over the player. */
	private static final double SHOWER_SPAWN_MIN = 2_500.0;

	/** Weather seconds a game second at {@code /skies speed 1}. Lightning and thunder keep real time. */
	public static final float PACE = 3.0f;

	/** The climate grid: cells this wide (metres), this many a side (98 km across, past where systems are kept). */
	public static final double CLIMATE_CELL = 2048.0;
	public static final int CLIMATE_N = 48;
	/** How fast the air cools with height, in vanilla's biome temperature a block. */
	private static final float LAPSE = 0.0043f;
	/** Vanilla's temperature where rain turns to snow. */
	private static final float SNOW_TEMPERATURE = 0.15f;

	/** Where a drift wraps: a whole number of every noise period the shader uses. */
	public static final double DRIFT_WRAP = 1_048_576.0;

	/** Today's and tomorrow's character, and how far the change has come. */
	public record Regimes(Regime today, Regime tomorrow, float f) {}

	/** The u32 seed. */
	public int seed;
	/** Seconds of weather since the world was first seen. */
	public double time;
	/** Real seconds this session: a flash and its thunder keep real time however fast the weather runs. */
	public double real;
	/** How far the wind has carried the air since then (for the clouds' fine detail), wrapped (Rust's {@code drift.0, drift.1}). */
	public double driftX;
	public double driftZ;
	public List<SimSystem> systems = new ArrayList<>();
	public Noise.Rng rng;
	/** Wind override: {angle (radians, the way it blows towards), speed (m/s)}; null for none. */
	public float[] windFix;
	/** The day's character, held; null lets the days follow one another. */
	public Regime regimeFix;
	/** Weather seconds a game second (time-lapse). */
	public float speed;
	public Strike strike;
	public List<Thunder> thunder = new ArrayList<>();
	/** The game clock in days (0 is 6:00 on the first day), set by the caller. */
	public double day;
	/** How much the hour stirs up cumulus, 0..1 (set by the caller from the time of day). */
	public float convection;
	/** The climate under the sky (asked of the world by the caller; not saved). */
	public Climate climate = new Climate();
	private final float[] spawnWait = new float[5];
	/** The regimes of the days so far, worked out once. */
	private final List<Regime> chain = new ArrayList<>();

	public Sim(int seed) {
		this.seed = seed;
		this.time = 0.0;
		this.real = 0.0;
		this.rng = new Noise.Rng(hash(seed) | 1);
		this.speed = 1.0f;
		this.day = 0.0;
		this.convection = 1.0f;
		// a new world's first day is showery: fair cumulus and showers in sight from its first minutes
		this.chain.add(Regime.SHOWERY);
	}

	/** The character of day {@code d} (each day follows from the one before). */
	public Regime regimeOf(long d) {
		int di = (int) Math.max(0L, Math.min(200_000L, d));
		while (chain.size() <= di) {
			Regime prev = chain.get(chain.size() - 1);
			int[] w = prev.next();
			int total = 0;
			for (int wi : w) {
				total += wi;
			}
			int roll = Integer.remainderUnsigned(hash(seed ^ chain.size() * 0x9E37_79B1), total);
			Regime pick = Regime.FAIR;
			for (int i = 0; i < w.length; i++) {
				if (Integer.compareUnsigned(roll, w[i]) < 0) {
					pick = Regime.REGIMES[i];
					break;
				}
				roll -= w[i];
			}
			chain.add(pick);
		}
		return chain.get(di);
	}

	/** Today's and tomorrow's character, and how far the change has come (it turns over through evening and night). */
	public Regimes regimes() {
		if (regimeFix != null) {
			return new Regimes(regimeFix, regimeFix, 0.0f);
		}
		long d = (long) Math.floor(day);
		float f = (float) (day - Math.floor(day));
		Regime a = regimeOf(d);
		Regime b = regimeOf(d + 1);
		return new Regimes(a, b, smooth(0.55f, 1.0f, f));
	}

	/**
	 * Where the wind blows towards (radians from +x, so 0 is east) and how fast (m/s): the day's wind, turning as one
	 * day gives way to the next, wandering and gusting through the day.
	 */
	public float[] wind() {
		if (windFix != null) {
			return new float[] {windFix[0], windFix[1]};
		}
		Regimes r = regimes();
		float[] wa = r.today().wind();
		float[] wb = r.tomorrow().wind();
		float fa = wa[0];
		float sa = wa[1];
		float fb = wb[0];
		float sb = wb[1];
		float t = r.f();
		// blend the directions the short way round
		float d = (fb - fa) % 360.0f;
		if (d > 180.0f) {
			d -= 360.0f;
		} else if (d < -180.0f) {
			d += 360.0f;
		}
		float from = fa + d * t + (vnoise1(day * 3.0, seed ^ 0x51) - 0.5f) * 70.0f;
		float speed = (sa + (sb - sa) * t) * (0.75f + 0.5f * vnoise1(day * 12.0 + 17.0, seed ^ 0x99));
		return new float[] {toRadians(from + 180.0f), speed};
	}

	/** Rust's {@code f32::to_radians}: times PI / 180 worked out in f32. */
	private static float toRadians(float deg) {
		final float radsPerDeg = (float) Math.PI / 180.0f;
		return deg * radsPerDeg;
	}

	/** The wind's direction as a unit vector {x, z}. */
	public float[] windDir() {
		float a = wind()[0];
		return new float[] {RustMath.cos(a), RustMath.sin(a)};
	}

	/** Weather seconds a game second: the pace times {@code /skies speed}. */
	public float rate() {
		return speed * PACE;
	}

	/**
	 * How wet the air is over {@code x, z}, 0..1: wet regions breed storms and fog, dry ones keep fair skies. Over land
	 * the world has described, half of it is the land's own, the rest the day's moist and dry tongues of air.
	 */
	public float humidity(double x, double z) {
		float a = vnoise2(x / 40_000.0, z / 40_000.0, seed ^ 0xabc);
		float b = vnoise2(x / 12_000.0, z / 12_000.0, seed ^ 0xdef);
		float air = RustMath.clamp(a * 0.7f + b * 0.3f, 0.0f, 1.0f);
		float[] c = climate.at(x, z);
		return c != null ? RustMath.clamp(0.5f * c[1] + 0.5f * air, 0.0f, 1.0f) : air;
	}

	/** How much of the land at {@code x, z} is arid country (deserts, badlands), 0..1: where the terrain mod has said. */
	private float arid(double x, double z) {
		Land l = climate.landAt(x, z);
		return l != null ? l.arid() : 0.0f;
	}

	/**
	 * The air's warmth over {@code x, z} in vanilla's biome temperature (snow below 0.15, plains 0.8, desert 2), and how
	 * much of the ground is sea. Mild until the world has said.
	 */
	public float[] air(double x, double z) {
		float[] c = climate.at(x, z);
		return c != null ? new float[] {c[0], c[2]} : new float[] {0.7f, 0.0f};
	}

	/**
	 * The height (y) of the freezing level over {@code x, z}: above it what falls is snow, below it rain. Low over cold
	 * land, high over warm; the day's air mass moves it, and it sinks a little at night.
	 */
	public float freezingLevel(double x, double z) {
		float shift = freezeShift();
		return freezeOver(x, z, shift);
	}

	/** The freezing level over {@code x, z} with the day's {@code shift}: from the land's snow line where known, else the air. */
	private float freezeOver(double x, double z, float shift) {
		Land l = climate.landAt(x, z);
		if (l != null) {
			return RustMath.clamp(l.snowLine() - 25.0f + shift, -64.0f, 2000.0f);
		}
		return freezeAt(air(x, z)[0], shift);
	}

	/** What the day's air mass and the hour do to the freezing level, in blocks. */
	private float freezeShift() {
		Regimes r = regimes();
		float shift = r.today().freezeShift() + (r.tomorrow().freezeShift() - r.today().freezeShift()) * r.f();
		float hour = (float) RustMath.remEuclid(day, 1.0);
		// coldest before dawn, warmest in the afternoon
		return shift - 20.0f * (1.0f - smooth(0.0f, 0.25f, hour) * (1.0f - smooth(0.55f, 0.95f, hour)));
	}

	/** Everything above {@code x, z}, combined. */
	public Sample at(double x, double z) {
		float[] wind = windDir();
		Acc acc = new Acc();
		for (SimSystem s : systems) {
			double r = s.reach();
			if (Math.abs(x - s.x) > r || Math.abs(z - s.z) > r) {
				continue;
			}
			acc.add(s.sample(x, z, wind[0], wind[1]));
		}
		return acc.finish();
	}

	/** Adds a system of {@code kind} centred at {@code x, z}, already {@code phase} of the way through its life. */
	public void add(Kind kind, double x, double z, float phase) {
		float wa = wind()[0];
		float h = humidity(x, z);
		float warmth = air(x, z)[0];
		float baseBg = background()[1];
		Noise.Rng r = rng;
		// (radius m, stretch, life s, angle), drawn in this order
		float radius;
		float stretch;
		float life;
		float angle;
		switch (kind) {
			case FAIR -> {
				radius = r.range(3000.0f, 7000.0f);
				stretch = r.range(1.0f, 1.8f);
				life = r.range(1500.0f, 3000.0f);
				angle = r.range(0.0f, 6.283f);
			}
			case SHOWER -> {
				radius = r.range(1500.0f, 3000.0f);
				stretch = r.range(1.0f, 1.4f);
				life = r.range(700.0f, 1300.0f);
				angle = r.range(0.0f, 6.283f);
			}
			case STORM -> {
				radius = r.range(3000.0f, 5500.0f);
				stretch = r.range(1.0f, 1.3f);
				life = r.range(2400.0f, 3800.0f);
				angle = r.range(0.0f, 6.283f);
			}
			// a front lies across the wind
			case FRONT -> {
				radius = r.range(10_000.0f, 16_000.0f);
				stretch = r.range(3.0f, 5.0f);
				life = r.range(4000.0f, 7000.0f);
				angle = wa + 1.5708f + r.range(-0.3f, 0.3f);
			}
			default -> {
				radius = r.range(14_000.0f, 26_000.0f);
				stretch = r.range(1.0f, 2.0f);
				life = r.range(4000.0f, 8000.0f);
				angle = r.range(0.0f, 6.283f);
			}
		}
		// cloud bases: lower in wet air, higher over hot, dry land
		float lift = 500.0f * RustMath.clamp(warmth - 0.8f, 0.0f, 1.2f) * (1.0f - h);
		float base = lift + switch (kind) {
			case FAIR -> baseBg + 300.0f * (0.5f - h) + r.range(-120.0f, 120.0f);
			case SHOWER -> baseBg * 0.85f + r.range(-80.0f, 80.0f);
			case STORM -> 650.0f + 350.0f * (1.0f - h) + r.range(-80.0f, 80.0f);
			case FRONT -> 380.0f + r.range(-80.0f, 160.0f);
			case DECK -> 450.0f + r.range(0.0f, 450.0f);
		};
		int seed = r.next();
		float power = r.range(0.7f, 1.15f);
		float vx = r.range(-1.2f, 1.2f);
		float vz = r.range(-1.2f, 1.2f);
		float strikeIn = r.range(3.0f, 12.0f);
		systems.add(new SimSystem(kind, x, z, radius, stretch, angle, life * phase, life, power, RustMath.max(base, 250.0f), seed,
				vx, vz, strikeIn, false));
	}

	/** The scattered cloud everywhere: {coverage, cumulus base}, for the day as it stands. */
	public float[] background() {
		Regimes r = regimes();
		float[] a = r.today().background();
		float[] b = r.tomorrow().background();
		float t = r.f();
		return new float[] {a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t};
	}

	/** How many of each kind the sky round the player should hold now. */
	private int target(Kind kind) {
		Regimes r = regimes();
		int i = kind.ordinal();
		float t = r.f();
		float n = r.today().targets()[i] * (1.0f - t) + r.tomorrow().targets()[i] * t;
		// heaped cloud grows with the day's heating and sinks away at night
		float heat = switch (kind) {
			// (fewer by night, not none: the day's cumulus thin to scattered stratocumulus)
			case FAIR -> 0.45f + 0.55f * convection;
			case SHOWER -> 0.35f + 0.65f * convection;
			case STORM -> 0.3f + 0.7f * convection;
			default -> 1.0f;
		};
		// (a new world's first day has showers but no thunder: a storm should be met, not shown on arrival)
		if (kind == Kind.STORM && regimeFix == null && day < 1.0) {
			return 0;
		}
		float v = RustMath.round(n * heat);
		return v > 0.0f ? (int) v : 0;
	}

	/**
	 * A place for a new system round the player: further away for storms and fronts, and more often upwind, so the
	 * weather that matters arrives rather than pops up overhead. Returns {x, z}.
	 */
	private double[] spawnPoint(double px, double pz, Kind kind) {
		float[] w = windDir();
		float wx = w[0];
		float wz = w[1];
		boolean upwind = (kind == Kind.STORM || kind == Kind.FRONT || kind == Kind.DECK) && rng.f() < 0.75f;
		double ang;
		if (upwind) {
			ang = (double) RustMath.atan2(-wz, -wx) + (double) rng.range(-0.8f, 0.8f);
		} else {
			ang = (double) rng.range(0.0f, (float) (Math.PI * 2.0));
		}
		// (cumulus and showers also build near at hand, so a shower now and then rains on the player)
		double lo = switch (kind) {
			case FAIR -> 3000.0;
			case SHOWER -> SHOWER_SPAWN_MIN;
			default -> SPAWN_MIN;
		};
		double hi = kind == Kind.STORM ? STORM_SPAWN_MAX : SPAWN_MAX;
		double d = lo + (hi - lo) * Math.sqrt((double) rng.f());
		return new double[] {px + StrictMath.cos(ang) * d, pz + StrictMath.sin(ang) * d};
	}

	/** Whether no system is within reach of {@code (px, pz)}: a fresh world, or the sky left behind after a long journey. */
	public boolean emptyAround(double px, double pz) {
		for (SimSystem s : systems) {
			double ex = s.x - px;
			double ez = s.z - pz;
			if (Math.sqrt(ex * ex + ez * ez) < SPAWN_MAX) {
				return false;
			}
		}
		return true;
	}

	/** Fills the sky round a player who has just arrived: systems scattered through their lives. */
	public void populate(double px, double pz) {
		for (Kind kind : Kind.KINDS) {
			int n = target(kind);
			for (int q = 0; q < n; q++) {
				double ang = (double) rng.range(0.0f, (float) (Math.PI * 2.0));
				double lo = kind == Kind.STORM || kind == Kind.FRONT ? 12_000.0 : 0.0;
				double d = lo + (32_000.0 - lo) * Math.sqrt((double) rng.f());
				float phase = rng.range(0.2f, 0.65f);
				double x = px + StrictMath.cos(ang) * d;
				double z = pz + StrictMath.sin(ang) * d;
				// (fewer showers and storms over the arid country, as when they are born later)
				if ((kind == Kind.SHOWER || kind == Kind.STORM) && rng.f() < 0.7f * arid(x, z)) {
					continue;
				}
				add(kind, x, z, phase);
			}
		}
	}

	/** Advances the weather by {@code dt} game seconds round a player at {@code px, pz}. */
	public void step(float dt, double px, double pz) {
		real += (double) dt;
		double real = this.real;
		// lightning keeps real time (it stops with the weather held, and does not hurry in a time-lapse)
		float flashDt = dt * RustMath.min(speed, 1.0f);
		dt = dt * rate();
		time += (double) dt;
		float[] w = wind();
		float wx = RustMath.cos(w[0]) * w[1];
		float wz = RustMath.sin(w[0]) * w[1];
		driftX = RustMath.remEuclid(driftX + (double) (wx * dt), DRIFT_WRAP);
		driftZ = RustMath.remEuclid(driftZ + (double) (wz * dt), DRIFT_WRAP);

		double time = this.time;
		List<double[]> strikes = new ArrayList<>();
		List<Integer> strikeSeeds = new ArrayList<>();
		for (SimSystem s : systems) {
			s.age += dt;
			s.x += (double) ((wx + s.vx) * dt);
			s.z += (double) ((wz + s.vz) * dt);
			if (s.kind == Kind.STORM) {
				float e = s.envelope() * s.power;
				if (e > 0.3f) {
					s.strikeIn -= flashDt;
					if (s.strikeIn <= 0.0f) {
						int h = hash(s.seed ^ RustMath.asU32(time) * (int) 2654435761L);
						float a = (float) (h & 0xffff) / 65536.0f * (float) (Math.PI * 2.0);
						float d = RustMath.sqrt((float) (h >>> 16) / 65536.0f) * s.r * 0.45f;
						strikes.add(new double[] {s.x + (double) (RustMath.cos(a) * d), s.z + (double) (RustMath.sin(a) * d)});
						strikeSeeds.add(h);
						float gap = 2.0f + 9.0f * (float) ((h >>> 5) & 0xff) / 255.0f;
						s.strikeIn = gap / e;
					}
				}
			}
		}
		for (int k = 0; k < strikes.size(); k++) {
			double x = strikes.get(k)[0];
			double z = strikes.get(k)[1];
			strike = new Strike(x, z, real, strikeSeeds.get(k));
			double ex = x - px;
			double ez = z - pz;
			double d = Math.sqrt(ex * ex + ez * ez);
			// sound covers 343 metres a second; thunder is heard within about twelve kilometres
			if (d < THUNDER_RANGE) {
				thunder.add(new Thunder(real + d / 343.0, x, z));
			}
		}
		systems.removeIf(s -> {
			double ex = s.x - px;
			double ez = s.z - pz;
			return !(s.age < s.life && Math.sqrt(ex * ex + ez * ez) < KEEP);
		});

		// refill the sky
		for (int i = 0; i < Kind.KINDS.length; i++) {
			Kind kind = Kind.KINDS[i];
			spawnWait[i] -= dt;
			if (spawnWait[i] > 0.0f) {
				continue;
			}
			int have = 0;
			for (SimSystem s : systems) {
				if (s.kind == kind) {
					have++;
				}
			}
			if (have < target(kind)) {
				// try a few places; wet air takes storms and showers, dry air keeps fair skies; thunderstorms need warm
				// air, and cold land and the sea take grey decks
				for (int tries = 0; tries < 4; tries++) {
					double[] p = spawnPoint(px, pz, kind);
					double x = p[0];
					double z = p[1];
					float h = humidity(x, z);
					float[] air = air(x, z);
					float t = air[0];
					float sea = air[1];
					float cold = 1.0f - smooth(0.0f, 0.5f, t);
					float arid = arid(x, z);
					float want = switch (kind) {
						case FAIR -> (0.5f + 0.5f * (1.0f - h)) * (1.0f - 0.5f * cold);
						case FRONT -> 0.6f + 0.4f * h;
						case DECK -> RustMath.min((0.6f + 0.4f * h) * (0.7f + 0.6f * cold + 0.5f * sea), 1.0f);
						// (and the arid country keeps its high, fair skies)
						case STORM -> smooth(0.2f, 0.75f, h) * smooth(0.15f, 0.7f, t) * (1.0f - 0.7f * arid);
						case SHOWER -> smooth(0.2f, 0.75f, h) * (1.0f - 0.7f * arid);
					};
					if (rng.f() < want) {
						add(kind, x, z, 0.0f);
						break;
					}
				}
			}
			spawnWait[i] = switch (kind) {
				case FAIR -> 40.0f;
				case SHOWER -> 60.0f;
				case STORM -> 150.0f;
				case FRONT -> 600.0f;
				case DECK -> 500.0f;
			};
		}
	}

	/** Starts drawing the weather into the grid centred on the cell holding {@code px, pz}. */
	public Raster rasterBegin(double px, double pz) {
		double c = CELL;
		Raster r = new Raster();
		r.originX = (Math.floor(px / c) - (double) (G / 2)) * c;
		r.originZ = (Math.floor(pz / c) - (double) (G / 2)) * c;
		return r;
	}

	/**
	 * Draws the next {@code rows} rows of the grid {@code r} into {@code words}, and once it is whole, the summary of
	 * the sky past its edge; true then. {@code fog} is how much valley fog the hour allows (0..1), cell by cell scaled
	 * by the air's humidity. The grid is drawn a band at a time so no one tick carries the cost of all of it. The words
	 * are u32s, as {@code int}s.
	 */
	public boolean rasterRows(Raster r, int rows, float fog, int[] words) {
		double c = CELL;
		double ox = r.originX;
		double oz = r.originZ;
		int ja = r.row;
		int jb = Math.min(r.row + rows, G);
		float[] wind = windDir();
		float[] bg0 = background();
		float bgCov = bg0[0];
		float bgBase = bg0[1];
		Acc[] acc = new Acc[(jb - ja) * G];
		for (int k = 0; k < acc.length; k++) {
			acc[k] = new Acc();
		}
		float freezeShift = freezeShift();
		for (SimSystem s : systems) {
			double reach = s.reach();
			long i0 = RustMath.asUsize(RustMath.max(Math.floor((s.x - reach - ox) / c), 0.0));
			long i1 = (long) RustMath.max(RustMath.min(Math.ceil((s.x + reach - ox) / c), (double) G - 1.0), -1.0);
			long j0 = RustMath.asUsize(RustMath.max(Math.floor((s.z - reach - oz) / c), (double) ja));
			long j1 = (long) RustMath.max(RustMath.min(Math.ceil((s.z + reach - oz) / c), (double) jb - 1.0), -1.0);
			if (i1 < i0 || j1 < j0) {
				continue;
			}
			for (int j = (int) j0; j <= (int) j1; j++) {
				for (int i = (int) i0; i <= (int) i1; i++) {
					double x = ox + ((double) i + 0.5) * c;
					double z = oz + ((double) j + 0.5) * c;
					Sample smp = s.sample(x, z, wind[0], wind[1]);
					if (smp.cov > 0.002f || smp.high > 0.002f) {
						acc[(j - ja) * G + i].add(smp);
					}
				}
			}
		}
		// the scattered cumulus everywhere else: more in wet air and by day
		float day = 0.45f + 0.55f * convection;
		for (int j = ja; j < jb; j++) {
			for (int i = 0; i < G; i++) {
				double x = ox + ((double) i + 0.5) * c;
				double z = oz + ((double) j + 0.5) * c;
				float h = humidity(x, z);
				// the land (with the pack's terrain mod): a windward slope lifts the air into cloud, the lee dries it,
				// and the arid country stays clear
				Climate.Lift lift = climate.lift(x, z, wind[0], wind[1]);
				Land land = climate.landAt(x, z);
				float up = lift != null ? RustMath.max(lift.lift(), 0.0f) : 0.0f;
				float down = lift != null ? RustMath.max(-lift.lift(), 0.0f) : 0.0f;
				h = RustMath.clamp(h + 0.15f * up - 0.15f * down, 0.0f, 1.0f);
				float arid = land != null ? land.arid() : 0.0f;
				Acc a = acc[(j - ja) * G + i];
				float bg = bgCov * (0.5f + 1.0f * h) * day * (1.0f + 1.2f * up) * (1.0f - 0.5f * down) * (1.0f - 0.85f * arid);
				float base = bgBase + 250.0f * (0.5f - h) - 300.0f * up;
				Sample scattered = new Sample();
				scattered.cov = bg;
				scattered.base = base;
				scattered.top = base + 300.0f + 700.0f * h * day;
				a.add(scattered);
				if (lift != null && land != null) {
					float l = lift.lift();
					float high = lift.high();
					// cloud caught on the windward heights in damp air, its base on the slopes below the tops, and
					// drizzle (snow over the snow line) from it on a grey or showery day
					float o = smooth(0.5f, 0.85f, h) * smooth(0.05f, 0.6f, l) * smooth(120.0f, 240.0f, high);
					// snow showers over the glaciers and the peaks above the snow line in damp air
					float flurry = smooth(0.5f, 0.8f, h) * smooth(-10.0f, 40.0f, high - land.snowLine()) * smooth(0.06f, 0.3f, bgCov);
					if (o > 0.02f || flurry > 0.02f) {
						Sample cap = new Sample();
						cap.cov = RustMath.min(0.65f * o + 0.35f * flurry, 0.9f);
						cap.base = RustMath.max(high - 45.0f, 70.0f);
						cap.top = high + 220.0f + 300.0f * o;
						cap.precip = (0.4f * o + 0.3f * flurry) * smooth(0.08f, 0.35f, bgCov);
						cap.layered = 0.6f;
						a.add(cap);
					}
				}
				Sample s = a.finish();
				float fogc = RustMath.min(fog * smooth(0.25f, 0.7f, h) + s.precip * 0.35f, 1.0f);
				int k = (j * G + i) * 4;
				words[k] = q(s.cov) | q(s.high) << 8 | q(s.precip) << 16 | q(s.storm) << 24;
				words[k + 1] = m(s.base) | m(s.top) << 16;
				words[k + 2] = q(fogc) | q(s.layered) << 8 | q(s.highY / 16000.0f) << 16 | q(h) << 24;
				// the freezing level (64 under y 0 .. ), the air's warmth and the sea
				float[] air = air(x, z);
				float freeze = freezeOver(x, z, freezeShift);
				words[k + 3] = m(freeze + 64.0f) | q(air[0] / 2.0f) << 16 | q(air[1]) << 24;
				r.freeze += freeze;
				r.warm += air[0];
				if (s.cov > 0.01f) {
					r.maxTop = RustMath.max(r.maxTop, s.top);
				}
				r.highSum += s.high * s.highY;
				r.highW += s.high;
				if (i < 4 || j < 4 || i >= G - 4 || j >= G - 4) {
					// the outer ring, averaged (heights weighted by cover): how the sky carries on to the horizon
					float w = RustMath.max(s.cov, 0.02f);
					r.ring[0] += s.cov;
					r.ring[1] += s.base * w;
					r.ring[2] += s.top * w;
					r.ring[3] += s.layered * w;
					r.ring[4] += s.precip;
					r.ring[5] += s.high;
					r.ring[6] += s.highY;
					r.ring[7] += h;
					r.n += 1.0f;
					r.wsum += w;
				}
			}
		}
		r.row = jb;
		if (jb < G) {
			return false;
		}
		// (the freezing level's average over the whole grid, for the sky past it)
		float freeze = r.freeze / (float) (G * G);
		float n = RustMath.max(r.n, 1.0f);
		float w = RustMath.max(r.wsum, 1e-3f);
		float[] g = r.ring;
		float[] vals = {g[0] / n, g[1] / w, g[2] / w, g[3] / w, g[4] / n, g[5] / n, g[6] / n, g[7] / n,
			RustMath.max(r.maxTop, bgBase + 1000.0f)};
		for (int t = 0; t < vals.length; t++) {
			words[WORDS + t] = Float.floatToRawIntBits(vals[t]);
		}
		// the height of the high cloud, one for all of it (anvils and cirrus), weighted by its cover
		float highY = r.highW > 0.01f ? r.highSum / r.highW : 9000.0f;
		words[WORDS + 11] = Float.floatToRawIntBits(highY);
		words[WORDS + 12] = Float.floatToRawIntBits(freeze);
		words[WORDS + 13] = Float.floatToRawIntBits(r.warm / (float) (G * G));
		return true;
	}

	/** A 0..1 value as a byte (Rust's {@code q} in {@code raster_rows}). */
	private static int q(float v) {
		return RustMath.asU32(RustMath.clamp(v, 0.0f, 1.0f) * 255.0f + 0.5f);
	}

	/** A height as sixteen bits (Rust's {@code m} in {@code raster_rows}). */
	private static int m(float v) {
		return RustMath.asU32(RustMath.clamp(v, 0.0f, 65535.0f) + 0.5f);
	}

	/**
	 * The freezing level (y) over air of warmth {@code t} (vanilla's biome temperature, at sea level), moved
	 * {@code shift} blocks by the day and hour: plains air (0.8) freezes about y 230, a snowy taiga's (-0.5) under the sea.
	 */
	public static float freezeAt(float t, float shift) {
		return RustMath.clamp(63.0f + (t - SNOW_TEMPERATURE) / LAPSE + shift, -64.0f, 2000.0f);
	}
}
