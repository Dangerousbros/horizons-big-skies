package horizons.wilds.env;

import horizons.wilds.WindMath;
import horizons.wilds.env.Habitat.Kind;
import horizons.wilds.land.Sky;
import horizons.wilds.scan.Scan;

/**
 * The state of the place the player stands in, as everything else reads it: the hour, the weather, the wind, how much
 * canopy, rock and water is around, and from those how active each kind of life is. One {@code Env} drives the sound,
 * the motes and the shaders, so they always agree (the crickets stop when the fireflies do). Ports Horizon Wilds
 * {@code mod/api/src/env.rs}; this class is its {@code Env} struct, the module's free functions its statics.
 *
 * <p>In the pack (docs/modpack-synergy.md) the place is read further: Ranges' map says what is out of sight but within
 * earshot (a big river, a waterfall, surf on a cliffed coast, hot springs and geysers, glacier ice, how exposed a ridge
 * stands, how arid the country is), and Big Skies says the weather (its wind, rain or snow, the storm, the fog, the
 * thunder it played). Without them those parts stay at nothing and the rest reads as before.
 *
 * <p>The Rust struct is {@code Copy}: {@link #copy()} is its copy (Rust's {@code Env { sun: 0.0, ..day }} is
 * {@code day.copy()} then the field set). Every {@code [f32; 2]} is a {@code float[2]}, every {@code [f64; 3]} a
 * {@code double[3]}. Nothing here touches the game.
 */
public final class Env {
	/** How much of a copper cave's steam vent {@code d} blocks off is heard (1 at hand, a half at 9 blocks, a tenth at 27). */
	public static float ventHeard(float d) {
		return 1.0f / (1.0f + (d / 9.0f) * (d / 9.0f));
	}

	/**
	 * How hard a copper cave's vent (the grate at block {@code g}) bursts at {@code seconds}, 0 to 1. James (1.0):
	 * "steam vents could be more dramatic". Each vent keeps its own beat, a burst every 9 to 16 seconds: a rush up in a
	 * quarter of a second, held a second, dying away over a second and a half.
	 */
	public static float ventBurst(double[] g, double seconds) {
		int h = Scan.hash3((int) g[0], (int) g[1], (int) g[2], 0xB0257);
		double period = 9.0 + 7.0 * (h & 0xFFFF) / 65535.0;
		double phase = period * (h >>> 16) / 65535.0;
		float t = (float) remEuclid(seconds + phase, period);
		if (t < 0.25f) {
			return t / 0.25f;
		} else if (t < 1.25f) {
			return 1.0f;
		} else {
			return 1.0f - smoothstep(1.25f, 2.75f, t);
		}
	}

	private static double remEuclid(double a, double b) {
		double r = a % b;
		return r < 0.0 ? r + Math.abs(b) : r;
	}

	/**
	 * The nearest vents' bursts ({@link #grates}) at {@code env.clock}, from {@code eye}: {heard (each as much as it is
	 * heard, over all of them heard), the hardest of them (for the steam)}.
	 */
	public static float[] ventBursts(Env env, double[] eye) {
		float heard = 0.0f, sum = 0.0f, hardest = 0.0f;
		int n = Math.min(env.grateCount & 0xFF, env.grates.length);
		for (int i = 0; i < n; i++) {
			double[] g = env.grates[i];
			float b = ventBurst(g, env.clock);
			double ex = g[0] + 0.5 - eye[0], ey = g[1] + 1.0 - eye[1], ez = g[2] + 0.5 - eye[2];
			float d = (float) Math.sqrt(ex * ex + ey * ey + ez * ez);
			float w = ventHeard(d);
			heard += b * w;
			sum += w;
			hardest = Math.max(hardest, b);
		}
		return new float[] {sum > 0.0f ? heard / sum : 0.0f, hardest};
	}

	/** The running water blocks heard (by {@link #heard}) that make {@link #running} 1: a big river at hand. */
	public static final float RUNNING = 220.0f;

	/**
	 * How much of the water {@code d} blocks off is heard (1 at hand, a half at 10 blocks): {@link #water} sums a
	 * chunk's water blocks by it, over 45.
	 */
	public static float heard(float d) {
		return 1.0f / (1.0f + (d / 10.0f) * (d / 10.0f));
	}

	public Habitat habitat = Habitat.habitat("minecraft:plains");
	/** 0 at night, 1 in full daylight. */
	public float sun = 1.0f;
	/** 1 at sunrise and at sunset, 0 an hour either side. */
	public float dawn;
	public float dusk;
	public float rain;
	public float thunder;
	/** 1 while it rains, drying over a few minutes after. */
	public float wetness;
	/** The way the wind blows (x, z), a unit vector, and how hard: 0 calm, 1 a gale. */
	public float[] wind = {1.0f, 0.0f};
	public float windSpeed = 0.2f;
	/** The gust of the moment, 0 to 1, moving over a few seconds. */
	public float gust = 0.5f;
	/** How much of the sky overhead is leaves, and how much is rock (a cave, a house). */
	public float canopy;
	public float enclosed;
	/**
	 * How far under the land the player is: 0 under the open sky, or by a skylight or a cave's mouth; 1 deep in a cave
	 * ({@link Cave#cave} at the head, over the land's tops round about). The land's top's sounds and motes fade out
	 * with it.
	 */
	public float under;
	/**
	 * The space round the listener ({@code room.rs}), for the echo: its size (blocks; 0 not yet known), how open to the
	 * sky, how hard its walls.
	 */
	public float roomSize;
	public float roomOpen;
	public float roomHard;
	/** Leaves within earshot, 0 to 1. */
	public float trees;
	/** Open water within earshot, 0 to 1; how much of it runs; water falling. */
	public float water;
	public float flowing;
	/**
	 * Running water within earshot by how much and how near, not held at a brook's ({@link #RUNNING} blocks heard, by
	 * {@link #heard}, to 1): a river under the rock's rush.
	 */
	public float running;
	public float falls;
	/** Where the water is from the player, a unit vector (x, z); zero when all around or none. */
	public float[] waterDir = {0.0f, 0.0f};
	/** 0 at sea level, 1 on a high summit. */
	public float altitude;
	/** The camera is under water. */
	public boolean submerged;

	// ---- from the pack's other mods (0 without them) ----
	/** What falls is snow (Big Skies), 0 to 1, and how stormy it is. */
	public float snow;
	public float storm;
	/** The fog round the player (Big Skies' valley fog and sea fog), 0 to 1. */
	public float fog;
	/** The cloud cover, 0 clear to 1 overcast (Big Skies'; without it, the rain's). */
	public float cover;
	/** A near thunderclap's start, fading over some seconds: the birds and the insects hush. */
	public float startle;
	/**
	 * The streams within earshot by size ({@link Rivers#streamVoices}: Ranges' widths and currents in the pack, else
	 * what the blocks show): a small stream babbling, a mid river rushing, a big river's roar (the rush under it); each
	 * the loudest of its size, where it is (x, z, a unit vector) and how far (0 at its bank to 1 far off, what its
	 * distance takes of its loudness: the further the duller).
	 */
	public float babble;
	public float[] babbleDir = {0.0f, 0.0f};
	public float babbleFar;
	public float rush;
	public float[] rushDir = {0.0f, 0.0f};
	public float rushFar;
	public float river;
	public float[] riverDir = {0.0f, 0.0f};
	public float riverFar;
	/**
	 * How slow the stream heard most runs (0 fast to 1 still: the slower the duller), and how much of the water near
	 * is a river wider than a brook (0 to 1: the block scan's brook and the shore's lapping give way to it).
	 */
	public float streamSlow;
	public float wide;
	/**
	 * A waterfall of the map within earshot, by its drop and width; and where the fall heard most is (the map's or
	 * the blocks').
	 */
	public float farFalls;
	public float[] fallsDir = {0.0f, 0.0f};
	/**
	 * How big the fall heard is (0 a cascade, 1 a big fall: {@link Rivers#fallSize}): the big waterfall's bed; and how
	 * close (0 to 1: its splash, the falls' near bed: {@link Rivers.Fall#close}).
	 */
	public float fallsBig;
	public float fallsClose;
	/** Surf on a cliffed coast, and where the sea is. */
	public float surf;
	public float[] seaDir = {0.0f, 0.0f};
	/** Hot springs and steam vents hissing and bubbling within earshot, and where. */
	public float springs;
	public float[] springsDir = {0.0f, 0.0f};
	/** A geyser's roar now (its eruption on the world's clock, by distance), and where. */
	public float geyser;
	public float[] geyserDir = {0.0f, 0.0f};
	/** The nearest hot vent (its middle, and how big it is across): steam drifts off it. */
	public double[] vent = new double[3];
	public float ventSize;
	/**
	 * Whether it has a tall column of steam rising off its pool (a geyser's, a big spring's: {@link #COLUMN_POOL});
	 * every hot pool has its low haze.
	 */
	public boolean ventColumn;
	/**
	 * A copper cave's steam vents (scan.rs {@code class::GRATE}, the blocks'): their hiss within earshot and where, and
	 * the grates nearest (the block's corner; {@code grateCount} of them) the steam rises from.
	 */
	public float grateHiss;
	public float[] grateDir = {0.0f, 0.0f};
	public double[][] grates = new double[4][3];
	/** How many of {@link #grates} are set (a u8). */
	public int grateCount;
	/**
	 * The vents' bursts ({@link #ventBurst}): heard (the nearest grates' bursts, each as much as it is heard, over
	 * their hiss: 0 to 1), and seen (the hardest any of them is bursting: more steam, rising higher).
	 */
	public float ventBurst;
	public float ventBursting;
	/** The slag (slag.rs: the copper caves' lava) heard, 0 to 1, and the way to it. */
	public float slag;
	public float[] slagDir = {0.0f, 0.0f};
	/** A clock for what keeps its own time (the vents' bursts), seconds; it runs only while the game does. */
	public double clock;
	/**
	 * The nearest volcano's crater (the middle of its lava's surface) and how wide its lava is across (0: none near,
	 * volcano.rs): smoke drifts off it and embers rise from its lava.
	 */
	public double[] volcano = new double[3];
	public float volcanoSize;
	/** Whether it is active (lava in its crater): a dormant one has no embers and at most a faint wisp of smoke. */
	public boolean volcanoActive;
	/**
	 * Foam on the water (Ranges' flow round the player): how much a stream's foam there is (0 to 1, the more and the
	 * rougher the water within reach), white water at a fall's foot (0 to 1, by its drop) and where that is (its pool's
	 * middle, and the fall's width: 0 for none), and surf breaking on a shore (0 to 1, the more on a cliffed coast and
	 * in a wind).
	 */
	public float foam;
	public float white;
	public double[] fallAt = new double[3];
	public float fallWidth;
	public float breakers;
	/** Glacier ice round about (1 standing on it): it creaks. */
	public float ice;
	/** How exposed the ground stands (0 a hollow, 1 a crest): the wind's moan on a ridge. */
	public float exposure;
	/** How deep into the arid country (0 its edge or outside, 1 deep in), and a salt pan's nearness. */
	public float arid;
	public float salt;
	/** Still water round about (a lake, a marsh): midges dance over it. */
	public float still;
	/**
	 * The sea near enough to be seen (Ranges' map: 0 none, 1 at it), and the way to it (a unit vector x z, zero when
	 * none is near): its swell rolls in from there.
	 */
	public float sea;
	public float[] seaWay = {0.0f, 0.0f};
	/** The waves are drawn (the setting): the foam on the water is theirs, and the motes leave it be. */
	public boolean waves;
	/** The wind in plants (the setting, wind.rs): the air the motes ride, gusts and all; null, they drift as before. */
	public WindMath.Air air;
	/** The way to the sun (a unit vector, x east, y up), for what the sun lights (steam). */
	public float[] sunDir = {0.0f, 1.0f, 0.0f};

	// ---- flying (flight.rs Flight) ----
	/**
	 * Flying, 0 on foot to 1 aloft: high over the ground or fast (creative flight, an elytra, a minecart, a boat),
	 * eased over a few seconds either way.
	 */
	public float flight;
	/** How high over the ground: 0 up to 24 blocks, 1 at 96 and over. Flying, the place below fades and dulls. */
	public float aloft;
	/** How fast through the air: 0 still, 1 at 40 blocks a second and over. */
	public float airspeed;

	/** {@code Env::default()}. */
	public Env() {
	}

	/** A copy, arrays and the habitat copied too (the Rust struct is {@code Copy}). */
	public Env copy() {
		Env e = new Env();
		e.habitat = habitat.copy();
		e.sun = sun;
		e.dawn = dawn;
		e.dusk = dusk;
		e.rain = rain;
		e.thunder = thunder;
		e.wetness = wetness;
		e.wind = wind.clone();
		e.windSpeed = windSpeed;
		e.gust = gust;
		e.canopy = canopy;
		e.enclosed = enclosed;
		e.under = under;
		e.roomSize = roomSize;
		e.roomOpen = roomOpen;
		e.roomHard = roomHard;
		e.trees = trees;
		e.water = water;
		e.flowing = flowing;
		e.running = running;
		e.falls = falls;
		e.waterDir = waterDir.clone();
		e.altitude = altitude;
		e.submerged = submerged;
		e.snow = snow;
		e.storm = storm;
		e.fog = fog;
		e.cover = cover;
		e.startle = startle;
		e.babble = babble;
		e.babbleDir = babbleDir.clone();
		e.babbleFar = babbleFar;
		e.rush = rush;
		e.rushDir = rushDir.clone();
		e.rushFar = rushFar;
		e.river = river;
		e.riverDir = riverDir.clone();
		e.riverFar = riverFar;
		e.streamSlow = streamSlow;
		e.wide = wide;
		e.farFalls = farFalls;
		e.fallsDir = fallsDir.clone();
		e.fallsBig = fallsBig;
		e.fallsClose = fallsClose;
		e.surf = surf;
		e.seaDir = seaDir.clone();
		e.springs = springs;
		e.springsDir = springsDir.clone();
		e.geyser = geyser;
		e.geyserDir = geyserDir.clone();
		e.vent = vent.clone();
		e.ventSize = ventSize;
		e.ventColumn = ventColumn;
		e.grateHiss = grateHiss;
		e.grateDir = grateDir.clone();
		e.grates = new double[grates.length][];
		for (int i = 0; i < grates.length; i++) {
			e.grates[i] = grates[i].clone();
		}
		e.grateCount = grateCount;
		e.ventBurst = ventBurst;
		e.ventBursting = ventBursting;
		e.slag = slag;
		e.slagDir = slagDir.clone();
		e.clock = clock;
		e.volcano = volcano.clone();
		e.volcanoSize = volcanoSize;
		e.volcanoActive = volcanoActive;
		e.foam = foam;
		e.white = white;
		e.fallAt = fallAt.clone();
		e.fallWidth = fallWidth;
		e.breakers = breakers;
		e.ice = ice;
		e.exposure = exposure;
		e.arid = arid;
		e.salt = salt;
		e.still = still;
		e.sea = sea;
		e.seaWay = seaWay.clone();
		e.waves = waves;
		e.air = air;
		e.sunDir = sunDir.clone();
		e.flight = flight;
		e.aloft = aloft;
		e.airspeed = airspeed;
		return e;
	}

	public static float smoothstep(float a, float b, float x) {
		float t = Math.clamp((x - a) / (b - a), 0.0f, 1.0f);
		return t * t * (3.0f - 2.0f * t);
	}

	/**
	 * How wide a hot spring's pool is (blocks across, as Ranges tells it) before a tall column of steam rises off it as
	 * well as its low haze: a small spring has the haze alone, as does a site with no hot pool at all (Ranges' faint
	 * steam at its middle) and a steam vent or fissure in the rock. Geysers always have the column. (The vent pool at
	 * {@code go hotspring}, its site's one hot pool, is 3.3 across and keeps its column.)
	 */
	public static final float COLUMN_POOL = 3.0f;

	/**
	 * How much white water and spray a fall of the game's own water throws up where it lands ({@link #white}), falling
	 * {@code drop} blocks, {@code width} wide: a little even off a short step of a cascade, a great deal off a tall wide
	 * fall.
	 */
	public static float fallWhite(float drop, float width) {
		return (0.2f + 0.8f * smoothstep(2.0f, 18.0f, drop)) * (0.6f + 0.4f * Math.min(width / 6.0f, 1.0f)) * (drop >= 2.0f ? 1.0f : 0.0f);
	}

	/** The way to the sun at {@code dayTime} ticks: rising in the east (x), overhead at noon, setting in the west. */
	public static float[] sunDir(long dayTime) {
		float t = Math.floorMod(dayTime, 24_000L);
		float a = (t + 500.0f) / 24_000.0f * (float) (2.0 * Math.PI);
		return new float[] {(float) Math.cos(a), (float) Math.sin(a), 0.0f};
	}

	/** The sun's share of the day at {@code dayTime} ticks (0 sunrise, 6000 noon): {sun, dawn, dusk}. */
	public static float[] dayParts(long dayTime) {
		float t = Math.floorMod(dayTime, 24_000L);
		// (vanilla's sun is on the horizon at 23,000 and 13,000, give or take)
		float elevation = (float) Math.sin((t + 500.0f) / 24_000.0f * (float) (2.0 * Math.PI));
		float sun = smoothstep(-0.12f, 0.22f, elevation);
		return new float[] {sun, around(t, 23_300.0f, 1100.0f), around(t, 12_700.0f, 1100.0f)};
	}

	private static float around(float t, float centre, float width) {
		float d = t - centre;
		d = d % 24_000.0f;
		if (d < 0.0f) {
			d += 24_000.0f;
		}
		d = Math.min(d, 24_000.0f - d);
		return (float) Math.exp(-(d / width) * (d / width));
	}

	static float hash1(long i, int seed) {
		long s = seed & 0xFFFFFFFFL;
		long h = i * 0x9E3779B97F4A7C15L ^ (s << 32 | s);
		h ^= h >>> 29;
		h *= 0xBF58476D1CE4E5B9L;
		h ^= h >>> 32;
		return (h & 0xFFFFFF) / 16_777_216.0f;
	}

	/** Smooth noise along a line, 0 to 1, one feature a unit. */
	public static float noise1(double x, int seed) {
		double i = Math.floor(x);
		float t = (float) (x - i);
		float s = t * t * (3.0f - 2.0f * t);
		float a = hash1((long) i, seed), b = hash1((long) i + 1, seed);
		return a + (b - a) * s;
	}

	/**
	 * The wind at {@code seconds} of the world's own time (so every player of a world has the same wind): {the way it
	 * blows x, z (a unit vector), how hard, the gust of the moment}. Rain and thunder freshen it, and so does height.
	 */
	public static float[] wind(double seconds, float rain, float thunder, float altitude) {
		// it backs and veers over ten minutes or so, and freshens and drops over a few
		float angle = (noise1(seconds / 620.0, 11) + 0.5f * noise1(seconds / 170.0, 12)) * (float) (2.0 * Math.PI) * 1.5f;
		float base = 0.1f + 0.34f * noise1(seconds / 210.0, 13) * (0.5f + noise1(seconds / 47.0, 14));
		float speed = Math.clamp(base + 0.25f * rain + 0.3f * thunder + 0.3f * altitude * (0.5f + base), 0.0f, 1.0f);
		float gust = Math.clamp(noise1(seconds / 6.5, 15) * 0.65f + noise1(seconds / 1.9, 16) * 0.35f, 0.0f, 1.0f);
		return new float[] {(float) Math.cos(angle), (float) Math.sin(angle), speed, gust};
	}

	/**
	 * The wind from Big Skies' weather: the way it blows toward (a unit vector) and its speed in m/s, made this mod's 0
	 * (calm) to 1 (a gale) and freshened by height and an exposed crest; the gust of the moment stays this mod's own
	 * ({@link #wind}'s last part). {dir x, dir z, speed}.
	 */
	public static float[] skyWind(float[] toward, float metres, float altitude, float exposure) {
		float len = (float) Math.sqrt(toward[0] * toward[0] + toward[1] * toward[1]);
		float dx = 1.0f, dz = 0.0f;
		if (len > 1e-4f) {
			dx = toward[0] / len;
			dz = toward[1] / len;
		}
		float base = Math.clamp(metres / 18.0f, 0.0f, 1.0f);
		float speed = Math.clamp(base + 0.25f * altitude * (0.5f + base) + 0.2f * exposure * base, 0.0f, 1.0f);
		return new float[] {dx, dz, speed};
	}

	/** {@link #skyWind} of Big Skies' wind as the bridge gives it ({@link Sky#wind()}). */
	public static float[] skyWind(Sky.SkyWind sky, float altitude, float exposure) {
		return skyWind(new float[] {sky.towardX(), sky.towardZ()}, sky.speed(), altitude, exposure);
	}

	/**
	 * The streams heard ({@link Rivers#streamVoices}) into the env, each part moving {@code k} of the way to them (1:
	 * at once); a way turns only while its stream is heard.
	 */
	public void hearStreams(Rivers.Voices v, float k) {
		Rivers.Voice[] voices = {v.babble, v.rush, v.roar};
		for (int i = 0; i < 3; i++) {
			Rivers.Voice voice = voices[i];
			float[] dir = i == 0 ? babbleDir : i == 1 ? rushDir : riverDir;
			float level = i == 0 ? babble : i == 1 ? rush : river;
			float far = i == 0 ? babbleFar : i == 1 ? rushFar : riverFar;
			level = follow(level, voice.level, k);
			if (voice.level > 0.01f) {
				dir[0] += (voice.dir[0] - dir[0]) * k;
				dir[1] += (voice.dir[1] - dir[1]) * k;
				// (how far: held while nothing is heard, so a stream fading out doesn't brighten)
				far = follow(far, 1.0f - voice.near, k);
			}
			if (i == 0) {
				babble = level;
				babbleFar = far;
			} else if (i == 1) {
				rush = level;
				rushFar = far;
			} else {
				river = level;
				riverFar = far;
			}
		}
		if (Math.max(Math.max(v.babble.level, v.rush.level), v.roar.level) > 0.01f) {
			streamSlow = follow(streamSlow, 1.0f - v.flow, k);
		}
		wide = follow(wide, v.wide, k);
	}

	private static float follow(float now, float to, float k) {
		return now + (Math.min(to, 1.0f) - now) * k;
	}

	/** How warm it is for things that need warmth: none in the cold, all from temperate up. */
	private float warm() {
		return smoothstep(0.2f, 0.45f, habitat.temp);
	}

	private float open() {
		return 1.0f - enclosed;
	}

	private float night() {
		return 1.0f - sun;
	}

	private float aboveWater() {
		return submerged ? 0.0f : 1.0f;
	}

	/** Birdsong: by day, loudest at dawn, hushed by rain and by a roof. */
	public float birds() {
		float hour = Math.min(sun * (0.55f + 0.45f * dusk) + 1.2f * dawn, 1.6f);
		return habitat.birds * hour * (1.0f - 0.85f * rain) * open() * aboveWater() * hush();
	}

	/** What a near thunderclap leaves of the birds' and insects' song for a while. */
	private float hush() {
		return 1.0f - 0.85f * Math.clamp(startle, 0.0f, 1.0f);
	}

	/** Crickets: from dusk through the night, where it is warm. */
	public float crickets() {
		float hour = Math.min(night() + 0.6f * dusk, 1.0f);
		return habitat.crickets * hour * warm() * (1.0f - 0.7f * rain) * open() * aboveWater() * hush();
	}

	/** Cicadas: in the heat of the day. */
	public float cicadas() {
		return habitat.cicadas * sun * sun * (1.0f - rain) * open() * aboveWater() * hush();
	}

	/** Frogs: at night and in the rain, near water. */
	public float frogs() {
		float hour = Math.min(night() + 0.5f * rain + 0.3f * dusk, 1.0f);
		float wet = Math.min(0.35f + 0.65f * Math.max(Math.max(water, rain), still), 1.0f);
		return habitat.frogs * hour * wet * warm() * open() * aboveWater();
	}

	public float owls() {
		return habitat.owls * night() * (1.0f - rain) * open() * aboveWater();
	}

	/** Water dripping in a cave. */
	public float drips() {
		float wet = switch (habitat.kind) {
			case DRIP_CAVE, LUSH_CAVE, DEEP_LUSH -> 1.0f;
			case MUSHROOM_CAVE -> 0.9f;
			case CAVE_RIVER -> 0.8f;
			case CRYSTAL -> 0.7f;
			case COPPER -> 0.6f;
			case ICE_CAVE -> 0.5f;
			case DEEP_DARK -> 0.4f;
			// (a desert's caves and their oases are dry: no drips, James RC3)
			case DRY_CAVE -> 0.0f;
			default -> 0.35f + 0.65f * wetness;
		};
		return enclosed * enclosed * wet * aboveWater();
	}

	/** Pollen and dust in the daylight. */
	public float pollen() {
		return habitat.pollen * sun * (1.0f - rain) * (1.0f - 0.6f * wetness) * aboveWater();
	}

	public float fluff() {
		float meadow = habitat.kind == Kind.PLAINS || habitat.kind == Kind.MEADOW || habitat.kind == Kind.CHERRY ? 1.0f : 0.0f;
		return meadow * sun * (1.0f - rain) * smoothstep(0.12f, 0.4f, windSpeed) * aboveWater();
	}

	public float fireflies() {
		float hour = Math.max(night() * (1.0f - dawn), 0.5f * dusk * night());
		// (a swamp's are out as the light goes, over its still water most)
		if (habitat.kind == Kind.SWAMP) {
			hour = Math.max(hour, dusk * (0.75f + 0.25f * Math.max(still, water)));
		}
		return habitat.fireflies * hour * warm() * (1.0f - rain) * aboveWater();
	}

	public float butterflies() {
		float calm = 1.0f - smoothstep(0.45f, 0.7f, windSpeed);
		return habitat.butterflies * sun * (1.0f - rain) * calm * warm() * aboveWater();
	}

	/** Gnats dancing over water in the evening. */
	public float gnats() {
		float hour = Math.min(dusk + 0.5f * dawn + 0.25f * sun, 1.0f);
		float w = Math.max(water, still * (1.0f - smoothstep(0.25f, 0.5f, windSpeed)));
		return Math.max(habitat.wet, 0.5f * still) * Math.min(w, 1.0f) * hour * warm() * (1.0f - rain) * aboveWater();
	}

	/** Mist lying on water and wet ground at daybreak (and all night in a swamp), until the wind takes it. */
	public float mist() {
		float swamp = habitat.kind == Kind.SWAMP ? 1.0f : 0.0f;
		float hour = Math.min(dawn + 0.45f * swamp * night(), 1.0f);
		float damp = Math.min(water + 0.5f * wetness, 1.0f) * habitat.wet;
		return hour * damp * (1.0f - smoothstep(0.25f, 0.55f, windSpeed)) * (1.0f - rain) * aboveWater();
	}

	/** Sunlight glinting off snow. */
	public float glint() {
		float snowy = habitat.temp < 0.15f ? 1.0f : 0.0f;
		return snowy * sun * (1.0f - rain) * open() * aboveWater();
	}

	/** Sand lifted by the wind. */
	public float sand() {
		float dry = habitat.kind == Kind.DESERT || habitat.kind == Kind.BADLANDS || habitat.kind == Kind.BEACH ? 1.0f : 0.0f;
		return dry * smoothstep(0.3f, 0.6f, windSpeed) * (1.0f - rain) * open() * aboveWater();
	}

	/** Dust hanging in still air under a roof, and fine dust drifting over the arid country by day. */
	public float dust() {
		float here = habitat.overworld() ? 1.0f : 0.0f;
		float desert = Math.max(arid, 0.6f * salt) * (0.3f + 0.7f * sun) * (1.0f - rain) * (1.0f - wetness) * open();
		return here * Math.max(smoothstep(0.5f, 0.9f, enclosed), 0.55f * desert) * aboveWater();
	}

	/** Snow blown off the ground in a wind: over glacier ice and snowfields, most on an exposed crest. */
	public float spindrift() {
		float snowy = Math.max(Math.max(ice, habitat.temp < 0.15f ? 0.6f : 0.0f), snow * 0.8f);
		float blow = smoothstep(0.3f, 0.65f, windSpeed * (0.75f + 0.5f * exposure + 0.5f * gust));
		return snowy * blow * (1.0f - 0.6f * rain * (1.0f - snow)) * open() * aboveWater();
	}

	/**
	 * How thick a spring's steam stands in this air, 0.1 to 1: thick in cold air, at night and in damp or foggy
	 * weather, thinned by a wind that carries it off, and mostly gone on a hot, dry, sunny day (the vapour condenses
	 * only where the air is cooler than the water).
	 */
	public float steamDensity() {
		// (the habitat's warmth: 0 frozen, 0.5 temperate, 1 scorching)
		float cold = 1.0f - smoothstep(0.15f, 0.85f, habitat.temp);
		float damp = Math.max(Math.max(Math.max(wetness, rain), fog), habitat.wet * 0.5f);
		float calm = 1.0f - 0.45f * Math.clamp(windSpeed, 0.0f, 1.0f);
		return Math.clamp((0.22f + 0.75f * cold + 0.3f * (1.0f - sun) + 0.35f * damp) * calm, 0.1f, 1.0f);
	}

	/** Steam drifting off a hot spring or vent close by. */
	public float steam() {
		return Math.max(Math.min(springs * 1.6f, 1.0f), geyser) * aboveWater();
	}

	/** The air shimmering over hot ground (not drawn for now: lib.rs {@code frame}). */
	public float shimmer() {
		if (habitat.kind == Kind.NETHER) {
			return habitat.heat;
		}
		float heat = Math.max(Math.max(habitat.heat, arid), 0.9f * salt);
		return heat * sun * sun * (1.0f - rain) * (1.0f - wetness) * open();
	}
}
