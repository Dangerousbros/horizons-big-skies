package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.say;

import horizons.wilds.env.Env;
import horizons.wilds.env.Habitat;
import horizons.wilds.motes.BeachFinds;
import horizons.wilds.motes.Motes;
import horizons.wilds.motes.Motes.Column;
import horizons.wilds.motes.Motes.Drawn;
import horizons.wilds.motes.Motes.Kind;
import horizons.wilds.motes.Motes.Light;
import horizons.wilds.motes.Motes.Mote;
import horizons.wilds.motes.Motes.Sprite;
import horizons.wilds.motes.Motes.Terrain;
import horizons.wilds.motes.Sprites;
import horizons.wilds.scan.Scan;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.function.Predicate;

/**
 * motes.rs's tests (the motes: what fills a meadow, a cave, a spring, a volcano and a stream, and how each moves and is
 * drawn), with the same numbers; and beach.rs's {@code finds_fade_in_rather_than_pop_in} for {@link BeachFinds}.
 */
final class MotesCheck {
	private MotesCheck() {
	}

	static final int GRASS = Scan.Class.GROUND + Habitat.Ground.GRASS.ordinal();

	/** A lawn: every column's top at 63, of {@code ground}, water or not. */
	static Terrain lawn(int ground, boolean water) {
		return (x, z) -> new Column(63, ground, water, false);
	}

	record Run(Motes motes, List<Drawn> drawn) {
	}

	static final double[] EYE = {0.5, 65.6, 0.5};
	static final float[] LOOK = {0.0f, 0.0f, 1.0f};

	static Run run(Env env, Terrain terrain, float seconds) {
		Motes motes = new Motes();
		for (int i = 0; i < (int) (seconds * 60.0f); i++) {
			motes.step(1.0f / 60.0f, EYE, LOOK, env, 1.0f, terrain);
		}
		List<Drawn> drawn = new ArrayList<>();
		motes.draw(EYE, env, drawn);
		return new Run(motes, drawn);
	}

	static List<Mote> of(Motes motes, Kind kind) {
		return motes.list().stream().filter(m -> m.kind() == kind).toList();
	}

	static boolean colorsInRange(List<Drawn> drawn) {
		for (Drawn d : drawn) {
			for (float c : d.color) {
				if (!(c >= 0.0f && c <= 1.0f)) {
					return false;
				}
			}
		}
		return true;
	}

	static Env env(String biome) {
		Env e = new Env();
		e.habitat = Habitat.habitat(biome);
		return e;
	}

	/** A stream running east at {@code speed} along z 0 to 8 (as rough as {@code rough}, and {@code west} west of x 0), banked by land either side. */
	static Terrain river(float speed, float rough, float west) {
		return new Terrain() {
			@Override
			public Column column(int x, int z) {
				return new Column(63, Scan.Class.GROUND, z >= 0 && z < 8, false);
			}

			@Override
			public float[] flow(double x, double z) {
				return z >= 0.0 && z < 8.0 ? new float[] {speed, 0.0f, x < 0.0 ? west : rough} : null;
			}
		};
	}

	static void run() {
		wavesTakeTheFoam();
		inACaveTheWindCarriesNothing();
		meadowAndForest();
		nothingInTheRain();
		steamOffVents();
		aVentBursts();
		spindriftAndSpring();
		steamOffTheSpringsWater();
		aVolcano();
		foamRidesTheWater();
		surfComesIn();
		eddiesBehindARock();
		currentAcrossANarrowStream();
		steamThickInTheCold();
		sandOnlyOverSand();
		currentsKeepTheirFirstLattice();
		narrowStreamsKeepTheirCurrent();
		findsFadeIn();
	}

	/** the_waves_take_the_foam_on_the_water */
	static void wavesTakeTheFoam() {
		Env wet = new Env();
		wet.foam = 1.0f;
		wet.white = 1.0f;
		wet.fallWidth = 6.0f;
		wet.breakers = 1.0f;
		wet.sea = 1.0f;
		wet.windSpeed = 1.0f;
		Env waves = wet.copy();
		waves.waves = true;
		boolean ok = true;
		for (Kind kind : new Kind[] {Kind.FOAM, Kind.EDDY, Kind.RAPIDS, Kind.SURF, Kind.SWELL, Kind.WHITECAP}) {
			ok &= Motes.activity(kind, wet) > 0.0f && Motes.activity(kind, waves) == 0.0f;
		}
		check(ok && Motes.activity(Kind.WHITE_WATER, waves) > 0.0f,
				"with the waves drawn, the foam on the water and the surf are theirs; the spray off a fall is still the motes'");
	}

	/** in_a_cave_the_wind_carries_nothing */
	static void inACaveTheWindCarriesNothing() {
		Env windy = env("minecraft:desert");
		windy.arid = 1.0f;
		windy.sun = 1.0f;
		windy.wind = new float[] {1.0f, 0.0f};
		windy.windSpeed = 0.9f;
		windy.gust = 0.8f;
		double[] open = drift(windy, lawn(Scan.Class.SOLID, false));
		// (the camera at 65.6, the land's top at 96 all round: a cave)
		Env cave = windy.copy();
		cave.under = 1.0f;
		cave.enclosed = 1.0f;
		double[] still = drift(cave, (x, z) -> new Column(95, Scan.Class.SOLID, false, false));
		Env plainsUnder = env("minecraft:plains");
		plainsUnder.sun = 1.0f;
		plainsUnder.under = 1.0f;
		check(open[1] > 5 && still[1] > 5 && open[0] > 0.5 && Math.abs(still[0]) < 0.15 * open[0]
						&& Motes.activity(Kind.SAND, cave) == 0.0f && Motes.activity(Kind.POLLEN, plainsUnder) == 0.0f,
				String.format(Locale.ROOT, "dust carried %.2f blocks downwind in the open, %.2f in a cave (%d and %d motes); nothing of the land's top in a cave",
						open[0], still[0], (int) open[1], (int) still[1]));
	}

	/** The mean drift downwind (x) of the dust after six seconds, and how many there are. */
	private static double[] drift(Env env, Terrain terrain) {
		Run r = run(env, terrain, 6.0f);
		List<Mote> dust = of(r.motes, Kind.DUST);
		double sum = 0.0;
		for (Mote m : dust) {
			sum += m.pos()[0] - m.home()[0];
		}
		return new double[] {dust.isEmpty() ? 0.0 : sum / dust.size(), dust.size()};
	}

	/** a_sunny_meadow_fills_with_pollen_and_a_night_forest_with_fireflies */
	static void meadowAndForest() {
		Env day = env("minecraft:meadow");
		day.sun = 1.0f;
		Run r = run(day, lawn(GRASS, false), 20.0f);
		int pollen = r.motes.count(Kind.POLLEN), butterflies = r.motes.count(Kind.BUTTERFLY);
		boolean sized = r.drawn.stream().allMatch(d -> d.size > 0.0f) && colorsInRange(r.drawn);
		boolean near = r.motes.list().stream().allMatch(m -> m.pos()[1] > 63.5 && Math.abs(m.pos()[0] - 0.5) < 40.0);
		check(pollen > 300 && butterflies >= 5 && r.motes.count(Kind.FIREFLY) == 0 && sized && near,
				"a sunny meadow: " + pollen + " pollen, " + butterflies + " butterflies, no fireflies; all near the camera and above the ground");
		Env night = env("minecraft:forest");
		night.sun = 0.0f;
		Run n = run(night, lawn(GRASS, false), 20.0f);
		check(n.motes.count(Kind.FIREFLY) > 40 && n.motes.count(Kind.POLLEN) == 0,
				"a forest at night: " + n.motes.count(Kind.FIREFLY) + " fireflies, no pollen");
	}

	/** nothing_flies_in_the_rain_or_with_the_setting_at_none */
	static void nothingInTheRain() {
		Env rain = env("minecraft:meadow");
		rain.sun = 1.0f;
		rain.rain = 1.0f;
		rain.wetness = 1.0f;
		int inRain = run(rain, lawn(GRASS, false), 10.0f).motes.len();
		Env day = env("minecraft:meadow");
		day.sun = 1.0f;
		Motes motes = new Motes();
		for (int i = 0; i < 600; i++) {
			motes.step(1.0f / 60.0f, EYE, LOOK, day, 0.0f, lawn(GRASS, false));
		}
		check(inRain == 0 && motes.isEmpty(), "nothing flies in the rain (" + inRain + ") or with the setting at none (" + motes.len() + ")");
	}

	static Env copperCave() {
		Env cave = env("ranges:copper_caves");
		cave.under = 1.0f;
		cave.enclosed = 1.0f;
		cave.grates = new double[][] {{3.0, 63.0, 2.0}, {-4.0, 63.0, 5.0}, {0.0, 0.0, 0.0}, {0.0, 0.0, 0.0}};
		cave.grateCount = 2;
		return cave;
	}

	/** steam_breathes_up_off_a_copper_caves_vents */
	static void steamOffVents() {
		Env cave = copperCave();
		Run r = run(cave, lawn(Scan.Class.SOLID, false), 8.0f);
		List<Mote> steam = of(r.motes, Kind.STEAM);
		boolean offGrates = steam.stream().allMatch(m -> {
			boolean nearOne = false;
			for (int i = 0; i < 2; i++) {
				double[] g = cave.grates[i];
				nearOne |= Math.hypot(m.pos()[0] - g[0] - 0.5, m.pos()[2] - g[2] - 0.5) < 6.0;
			}
			return nearOne && m.pos()[1] >= 64.0 && m.pos()[1] < 80.0;
		});
		boolean risen = steam.stream().anyMatch(m -> m.pos()[1] > 65.5);
		boolean plumes = r.drawn.stream().anyMatch(d -> d.sprite == Sprite.PLUME) && colorsInRange(r.drawn);
		Kind[] tops = {Kind.POLLEN, Kind.FLUFF, Kind.FIREFLY, Kind.BUTTERFLY, Kind.GNAT, Kind.MIST, Kind.GLINT, Kind.SAND, Kind.SPINDRIFT};
		long ofTops = r.motes.list().stream().filter(m -> Arrays.asList(tops).contains(m.kind())).count();
		Env none = cave.copy();
		none.grateCount = 0;
		int noGrate = run(none, lawn(Scan.Class.SOLID, false), 6.0f).motes.count(Kind.STEAM);
		check(steam.size() > 6 && offGrates && risen && plumes && ofTops == 0 && noGrate == 0,
				"steam breathes up off a copper cave's vents: " + steam.size() + " wisps, each off a grate, risen; none of the land's top; no grate, no steam");
	}

	/** a_vent_bursts_now_and_then */
	static void aVentBursts() {
		Env cave = copperCave();
		Motes motes = new Motes();
		long calmSum = 0, burstSum = 0;
		int calmN = 0, burstN = 0, most = 0;
		List<Double> calmTops = new ArrayList<>(), burstTops = new ArrayList<>();
		for (int step = 0; step < 60 * 60; step++) {
			cave.clock = step / 60.0;
			float[] b = Env.ventBursts(cave, EYE);
			cave.ventBurst = b[0];
			cave.ventBursting = b[1];
			motes.step(1.0f / 60.0f, EYE, LOOK, cave, 1.0f, lawn(Scan.Class.SOLID, false));
			List<Mote> steam = of(motes, Kind.STEAM);
			most = Math.max(most, steam.size());
			for (Mote m : steam) {
				if (m.age() + 1.0f / 60.0f >= m.life()) {
					(m.more()[1] > 1.0f ? burstTops : calmTops).add(m.pos()[1] - 64.0);
				}
			}
			if (step < 60 * 10) {
				continue;
			}
			if (cave.ventBursting > 0.9f) {
				burstSum += steam.size();
				burstN++;
			} else if (cave.ventBursting == 0.0f) {
				calmSum += steam.size();
				calmN++;
			}
		}
		double calm = (double) calmSum / Math.max(calmN, 1), burst = (double) burstSum / Math.max(burstN, 1);
		double calmTop = mean(calmTops), burstTop = mean(burstTops);
		say(String.format(Locale.ROOT, "        vents (motes setting 1): between bursts %.0f wisps, each dying %.1f blocks up; bursting %.0f wisps, a burst's dying %.1f up (%d frames of bursts); the most at once %d",
				calm, calmTop, burst, burstTop, burstN, most));
		Motes three = new Motes();
		int mostThree = 0;
		for (int step = 0; step < 60 * 40; step++) {
			cave.clock = step / 60.0;
			float[] b = Env.ventBursts(cave, EYE);
			cave.ventBurst = b[0];
			cave.ventBursting = b[1];
			three.step(1.0f / 60.0f, EYE, LOOK, cave, 3.0f, lawn(Scan.Class.SOLID, false));
			mostThree = Math.max(mostThree, three.count(Kind.STEAM));
		}
		float budget = Motes.budget(Kind.STEAM)[0];
		check(burstN > 60 && calmTop > 3.5 && burst > 1.3 * calm && burstTop > 1.4 * calmTop && most <= budget + 1.0f
						&& mostThree <= budget * 3.0f + 1.0f,
				String.format(Locale.ROOT, "a vent bursts now and then: %.0f wisps %.1f high between, %.0f wisps %.1f high bursting; at most %d (setting 3: %d)",
						calm, calmTop, burst, burstTop, most, mostThree));
	}

	private static double mean(List<Double> v) {
		double s = 0.0;
		for (double d : v) {
			s += d;
		}
		return s / Math.max(v.size(), 1);
	}

	static Env spring(Env base) {
		Env e = base.copy();
		e.springs = 1.0f;
		e.vent = new double[] {6.0, 63.0, 4.0};
		e.ventSize = 8.0f;
		e.ventColumn = true;
		return e;
	}

	/** spindrift_blows_over_the_ice_and_steam_rises_off_a_spring */
	static void spindriftAndSpring() {
		Env windy = env("minecraft:snowy_slopes");
		windy.ice = 1.0f;
		windy.windSpeed = 0.8f;
		windy.gust = 0.7f;
		windy.exposure = 0.8f;
		int spindrift = run(windy, lawn(Scan.Class.SOLID, false), 5.0f).motes.count(Kind.SPINDRIFT);
		Env spring = spring(new Env());
		Run r = run(spring, lawn(Scan.Class.WATER, true), 8.0f);
		List<Mote> steam = of(r.motes, Kind.STEAM);
		boolean placed = steam.stream().allMatch(m -> Math.abs(m.pos()[0] - 6.0) < 30.0 && m.pos()[1] > 63.0);
		Env noVent = spring.copy();
		noVent.ventSize = 0.0f;
		Run none = run(noVent, lawn(Scan.Class.WATER, true), 4.0f);
		Env small = spring.copy();
		small.ventColumn = false;
		Run haze = run(small, lawn(Scan.Class.WATER, true), 6.0f);
		int offRock = run(spring, lawn(Scan.Class.GROUND, false), 4.0f).motes.count(Kind.STEAM);
		check(spindrift > 60 && steam.size() > 10 && placed && colorsInRange(r.drawn)
						&& none.motes.count(Kind.STEAM) + none.motes.count(Kind.HAZE) == 0
						&& haze.motes.count(Kind.STEAM) == 0 && haze.motes.count(Kind.HAZE) > 10 && offRock == 0,
				"spindrift over the ice (" + spindrift + "), steam off a spring (" + steam.size() + "); no vent, none; a small spring its haze ("
						+ haze.motes.count(Kind.HAZE) + "), no column; none off the rock");
	}

	/** steam_rises_off_the_springs_water */
	static void steamOffTheSpringsWater() {
		Terrain terraces = (x, z) -> {
			if (x >= 0 && x < 6 && z >= 0 && z < 6) {
				return new Column(70, Scan.Class.WATER, true, false);
			} else if (x >= 6 && x < 10 && z >= 1 && z < 5) {
				return new Column(68, Scan.Class.WATER, true, false);
			} else if (x >= 18 && x < 28 && z >= -4 && z < 6) {
				// (the site's great pool, further off, at the vent's height)
				return new Column(70, Scan.Class.WATER, true, false);
			} else if (x >= 50) {
				// (a lake well away from it, at its height: no steam)
				return new Column(70, Scan.Class.WATER, true, false);
			}
			return new Column(70, Scan.Class.SOLID, false, false);
		};
		Env spring = new Env();
		spring.springs = 1.0f;
		spring.vent = new double[] {2.5, 71.0, 2.5};
		spring.ventSize = 6.0f;
		spring.ventColumn = true;
		Run r = run(spring, terraces, 12.0f);
		Predicate<Mote> on = m -> {
			Column c = terraces.column((int) Math.floor(m.home()[0]), (int) Math.floor(m.home()[2]));
			return c != null && c.water();
		};
		List<Mote> steam = of(r.motes, Kind.STEAM);
		boolean wisps = steam.stream().allMatch(m -> on.test(m) && m.home()[0] < 6.0 && m.home()[1] > 70.5);
		List<Mote> haze = of(r.motes, Kind.HAZE);
		boolean hazeOn = haze.stream().allMatch(on);
		boolean low = haze.stream().allMatch(m -> m.pos()[1] - m.home()[1] < 3.0);
		float ventPool = count(haze, 0.0, 6.0) / 36.0f, terrace = count(haze, 6.0, 10.0) / 16.0f, great = count(haze, 18.0, 28.0) / 100.0f;
		boolean offLake = haze.stream().allMatch(m -> m.home()[0] < 40.0);
		boolean mist = r.drawn.stream().filter(d -> d.sprite == Sprite.MIST).allMatch(d -> d.glow == Light.VAPOUR && d.color[3] <= 0.4f);
		check(steam.size() > 10 && wisps && haze.size() > 40 && hazeOn && low && ventPool > terrace && terrace > 0.0f && great > 0.0f && offLake && mist,
				String.format(Locale.ROOT, "steam off the spring's water: %d wisps all off the vent's pool; %d haze over the pools (%.2f a column over the vent's pool, %.2f the terrace, %.2f the great pool), none off the rock or on the lake",
						steam.size(), haze.size(), ventPool, terrace, great));
	}

	private static float count(List<Mote> haze, double from, double to) {
		return haze.stream().filter(m -> m.home()[0] >= from && m.home()[0] < to).count();
	}

	/** A volcano's cone round a crater of lava at {@code y}, {@code at} its middle (motes.rs's test {@code Crater}). */
	static Terrain crater(double[] at, int y) {
		return (x, z) -> {
			double r = Math.hypot(x + 0.5 - at[0], z + 0.5 - at[1]);
			if (r < 4.5) {
				return new Column(y, Scan.Class.LAVA, false, false);
			}
			return new Column(y + 3 - ((int) r - 4) / 2, Scan.Class.SOLID, false, false);
		};
	}

	static Env windyVolcano(double[] at, int y) {
		Env e = new Env();
		e.volcano = new double[] {at[0], y + 0.9, at[1]};
		e.volcanoSize = 9.0f;
		e.volcanoActive = true;
		e.wind = new float[] {1.0f, 0.0f};
		e.windSpeed = 0.4f;
		return e;
	}

	/** a_volcano_smokes_and_throws_up_embers */
	static void aVolcano() {
		// far off: its plume, no embers
		double[] far = {90.0, 60.0};
		int y = 140;
		Run r = run(windyVolcano(far, y), crater(far, y), 60.0f);
		List<Mote> smoke = of(r.motes, Kind.SMOKE);
		List<Mote> high = smoke.stream().filter(m -> m.pos()[1] > y + 12.0).toList();
		boolean tall = !high.isEmpty() && smoke.stream().anyMatch(m -> m.pos()[1] > y + 35.0);
		long low = smoke.stream().filter(m -> m.pos()[1] - m.home()[1] < 5.0).count();
		double lean = high.stream().mapToDouble(m -> m.pos()[0] - m.home()[0]).average().orElse(0.0);
		List<Drawn> puffs = r.drawn.stream().filter(d -> d.sprite == Sprite.PLUME).toList();
		boolean thin = puffs.size() > 40 && puffs.stream().allMatch(d -> d.color[3] <= 0.16f && d.color[0] < 0.6f && d.glow == Light.VAPOUR);
		check(smoke.size() > 60 && r.motes.count(Kind.EMBER) == 0 && tall && low >= 3 && lean > 8.0 && thin,
				String.format(Locale.ROOT, "a volcano far off: %d puffs, %d at the crater, the plume leaning %.1f downwind, thin; no embers", smoke.size(), low, lean));
		// close by: embers off the lava, gone within a few blocks
		double[] near = {6.0, 8.0};
		int ny = 64;
		Run c = run(windyVolcano(near, ny), crater(near, ny), 6.0f);
		List<Mote> embers = of(c.motes, Kind.EMBER);
		boolean onLava = embers.stream().allMatch(m -> Math.hypot(m.home()[0] - near[0], m.home()[2] - near[1]) < 5.3 && m.pos()[1] - m.home()[1] < 6.0);
		boolean glow = c.drawn.stream().anyMatch(d -> d.glow == Light.OWN && d.color[0] == 1.0f);
		Env none = windyVolcano(near, ny);
		none.volcanoSize = 0.0f;
		Run n = run(none, crater(near, ny), 6.0f);
		Env dormant = windyVolcano(near, ny);
		dormant.volcanoActive = false;
		Run d = run(dormant, crater(near, ny), 60.0f);
		int wisp = d.motes.count(Kind.SMOKE);
		check(embers.size() > 10 && onLava && glow && n.motes.count(Kind.SMOKE) + n.motes.count(Kind.EMBER) == 0
						&& d.motes.count(Kind.EMBER) == 0 && wisp >= 1 && wisp <= 25,
				"a volcano close by: " + embers.size() + " embers off the lava, glowing; none without a crater; a dormant one a wisp of " + wisp);
	}

	/** foam_rides_the_water */
	static void foamRidesTheWater() {
		Env flowing = new Env();
		flowing.foam = 1.0f;
		Run r = run(flowing, river(1.2f, 0.2f, 0.2f), 12.0f);
		List<Mote> foam = of(r.motes, Kind.FOAM);
		boolean onIt = foam.stream().allMatch(m -> m.pos()[2] >= 0.0 && m.pos()[2] < 8.0 && Math.abs(m.pos()[1] - 63.91) < 0.01);
		double mean = foam.stream().mapToDouble(m -> m.vel()[0]).average().orElse(0.0);
		long lying = r.drawn.stream().filter(d -> d.flat > 1.0f).count();
		Env some = flowing.copy();
		some.foam = 0.3f;
		Run rapid = run(some, river(0.05f, 0.0f, 1.0f), 12.0f);
		long west = rapid.motes.list().stream().filter(m -> m.kind() == Kind.FOAM && m.pos()[0] < 0.0).count();
		long east = rapid.motes.list().stream().filter(m -> m.kind() == Kind.FOAM && m.pos()[0] >= 0.0).count();
		int still = run(flowing, lawn(Scan.Class.GROUND, true), 6.0f).motes.count(Kind.FOAM);
		check(foam.size() > 40 && onIt && Math.abs(mean - 1.2) < 0.3 && lying > 40 && colorsInRange(r.drawn) && west > 2 * east && still == 0,
				String.format(Locale.ROOT, "foam drifts down a stream at %.2f (it runs at 1.2): %d flecks on it, %d lying flat; %d on a rapid, %d on smooth water; none without a current",
						mean, foam.size(), lying, west, east));

		Env fall = new Env();
		fall.white = 1.0f;
		fall.fallAt = new double[] {4.0, 63.0, 4.0};
		fall.fallWidth = 4.0f;
		Run f = run(fall, river(0.5f, 0.5f, 0.5f), 6.0f);
		List<Mote> white = of(f.motes, Kind.WHITE_WATER);
		boolean round = white.stream().allMatch(m -> Math.abs(m.pos()[0] - 4.0) < 12.0 && m.pos()[2] >= -2.0 && m.pos()[2] < 10.0);
		check(white.size() > 30 && round, "white water round a fall's foot: " + white.size());

		Env shore = new Env();
		shore.breakers = 1.0f;
		Run s = run(shore, river(0.0f, 0.0f, 0.0f), 8.0f);
		List<Mote> surf = of(s.motes, Kind.SURF);
		boolean toBank = surf.stream().allMatch(m -> (m.more()[1] < 0.0f) == (m.home()[2] < 4.0) && Math.abs(m.more()[0]) < 0.01f);
		List<Drawn> lines = s.drawn.stream().filter(d -> d.flat == 4.5f).toList();
		boolean along = lines.stream().allMatch(d -> Math.abs(Math.cos(d.spin)) > 0.99);
		check(surf.size() > 20 && toBank && lines.size() > 10 && along,
				"surf along a shore: " + surf.size() + " washing toward the bank nearest, " + lines.size() + " lines lying along it");
	}

	/** surf_comes_in_with_the_waves */
	static void surfComesIn() {
		boolean wash = Motes.wash(0.0f) < 0.01f && Motes.wash(0.3f) > 0.99f && Motes.wash(0.97f) < 0.01f;
		Env shore = new Env();
		shore.breakers = 1.0f;
		Terrain t = river(0.0f, 0.0f, 0.0f);
		Motes motes = run(shore, t, 6.0f).motes;
		double furthest = 0.0, least = Double.MAX_VALUE;
		Mote first = null;
		for (int i = 0; i < (int) (Motes.WAVE * 60.0f); i++) {
			motes.step(1.0f / 60.0f, EYE, LOOK, shore, 1.0f, t);
			Mote m = motes.list().stream().filter(x -> x.kind() == Kind.SURF).findFirst().orElse(null);
			if (m == null) {
				continue;
			}
			first = m;
			double inland = (m.pos()[0] - m.home()[0]) * m.more()[0] + (m.pos()[2] - m.home()[2]) * m.more()[1];
			furthest = Math.max(furthest, inland);
			least = Math.min(least, inland);
		}
		check(wash && first != null && furthest > 1.0 && least < 0.05,
				String.format(Locale.ROOT, "surf washes up with each wave and draws back: from %.2f to %.2f", least, furthest));
	}

	/** eddies_turn_behind_a_rock */
	static void eddiesBehindARock() {
		Env env = new Env();
		env.foam = 1.0f;
		Run r = run(env, rocky(true), 10.0f);
		List<Mote> eddies = of(r.motes, Kind.EDDY);
		boolean behind = eddies.stream().allMatch(m -> m.pos()[0] > 1.0 && Math.abs(m.pos()[2] - 5.0) < 4.0);
		boolean turning = eddies.stream().allMatch(m -> Math.abs(m.more()[0]) > 1.0f);
		boolean swirl = r.drawn.stream().anyMatch(d -> d.sprite == Sprite.SWIRL);
		int open = run(env, rocky(false), 10.0f).motes.count(Kind.EDDY);
		check(!eddies.isEmpty() && behind && turning && swirl && open == 0,
				"eddies turn behind a rock (" + eddies.size() + "), none on open water");
	}

	/** A wide stream running east, a rock at x 0..2, z 4..6. */
	static Terrain rocky(boolean rock) {
		return new Terrain() {
			@Override
			public Column column(int x, int z) {
				boolean stone = rock && x >= 0 && x < 2 && z >= 4 && z < 6;
				return new Column(63, Scan.Class.GROUND, !stone && z >= -20 && z < 30, false);
			}

			@Override
			public float[] flow(double x, double z) {
				return z >= -20.0 && z < 30.0 ? new float[] {1.4f, 0.0f, 0.3f} : null;
			}
		};
	}

	/** the_current_is_known_across_a_narrow_stream_and_on_running_water */
	static void currentAcrossANarrowStream() {
		Terrain brook = new Terrain() {
			boolean wet(double x, double z) {
				return Math.abs(z - 0.6 * x - 4.0) < 1.0;
			}

			@Override
			public Column column(int x, int z) {
				return new Column(63, Scan.Class.GROUND, wet(x + 0.5, z + 0.5), false);
			}

			@Override
			public float[] flow(double x, double z) {
				double px = Math.round(x / 4.0) * 4.0, pz = Math.round(z / 4.0) * 4.0;
				return wet(px, pz) ? new float[] {0.86f, 0.51f, 0.2f} : null;
			}
		};
		int nearest = 0, read = 0;
		for (int i = 0; i < 80; i++) {
			double x = i * 0.5, z = 0.6 * i * 0.5 + 4.0;
			nearest += brook.flow(x, z) != null ? 1 : 0;
			read += Motes.current(brook, x, z) != null ? 1 : 0;
		}
		Terrain spill = (x, z) -> new Column(63, Scan.Class.WATER, true, x > 0);
		float[] c = Motes.current(spill, 1.5, 0.5);
		check(read > nearest && read >= 72 && c != null && c[0] > 0.9f && Math.abs(c[1]) < 0.1f && Motes.current(spill, -3.5, 0.5) == null,
				read + " of 80 points across a narrow brook read (" + nearest + " by the nearest point alone); running water flows away from its source ("
						+ (c == null ? "none" : c[0] + " " + c[1]) + ")");
	}

	/** steam_is_thick_in_the_cold_and_thin_in_the_heat */
	static void steamThickInTheCold() {
		Env cold = env("minecraft:snowy_plains");
		cold.sun = 0.0f;
		cold.windSpeed = 0.05f;
		Env hot = env("minecraft:desert");
		hot.sun = 1.0f;
		hot.windSpeed = 0.3f;
		boolean density = cold.steamDensity() > 0.9f && hot.steamDensity() < 0.25f;
		int thick = run(spring(cold), lawn(Scan.Class.WATER, true), 10.0f).motes.count(Kind.STEAM);
		int thin = run(spring(hot), lawn(Scan.Class.WATER, true), 10.0f).motes.count(Kind.STEAM);
		Env windyCold = cold.copy();
		windyCold.wind = new float[] {1.0f, 0.0f};
		windyCold.windSpeed = 0.7f;
		Run r = run(spring(windyCold), lawn(Scan.Class.WATER, true), 10.0f);
		List<Mote> high = r.motes.list().stream().filter(m -> m.kind() == Kind.STEAM && m.pos()[1] > 65.0).toList();
		double lean = high.stream().mapToDouble(m -> m.pos()[0] - m.home()[0]).average().orElse(0.0);
		boolean vapour = r.drawn.stream().filter(d -> d.sprite == Sprite.PLUME).allMatch(d -> d.glow == Light.VAPOUR);
		check(density && thick > 3 * thin && !high.isEmpty() && lean > 0.5 && vapour,
				String.format(Locale.ROOT, "steam thick in the cold (%d wisps, density %.2f), thin in the heat (%d, %.2f); downwind %.2f in a wind",
						thick, cold.steamDensity(), thin, hot.steamDensity(), lean));
	}

	/** sand_blows_only_over_sand */
	static void sandOnlyOverSand() {
		Env windy = env("minecraft:desert");
		windy.sun = 1.0f;
		windy.windSpeed = 0.8f;
		int sand = run(windy, lawn(Scan.Class.GROUND + Habitat.Ground.SAND.ordinal(), false), 5.0f).motes.count(Kind.SAND);
		int rock = run(windy, lawn(Scan.Class.SOLID, false), 5.0f).motes.count(Kind.SAND);
		check(sand > 50 && rock == 0, "sand blows over sand (" + sand + "), not over rock (" + rock + ")");
	}

	/**
	 * (Java, RC3) A stream narrower than Ranges' lattice: two blocks wide, slanting across it (x = z / 2 + 9.5), the
	 * lattice's points four apart, so of the points round a column in it the stream's are few and the rest stand on its
	 * dry banks. Its current is read nearly all along it, where every point voting lost it at most of its columns;
	 * beside a pond (the off points on water) the still water outvotes it as before.
	 */
	static void narrowStreamsKeepTheirCurrent() {
		java.util.function.BiPredicate<Integer, Integer> stream = (x, z) -> Math.abs(x - 0.5 * z - 9.5) <= 1.0;
		java.util.function.BiPredicate<Integer, Integer> pond = (x, z) -> true;
		Motes.Currents c = new Motes.Currents();
		List<float[]> pts = new ArrayList<>();
		int n = 16;
		for (int k = 0; k < n * n; k++) {
			int ax = -8 + (k % n) * 4, az = -8 + (k / n) * 4;
			pts.add(stream.test(ax, az) ? new float[] {0.3f, 0.6f, 0.1f} : null);
		}
		c.hear(new int[] {-8, -8}, 4, n, pts);
		int cols = 0, kept = 0, old = 0, byPond = 0;
		for (int z = 4; z < 40; z++) {
			for (int x = 4; x < 40; x++) {
				if (!stream.test(x, z)) {
					continue;
				}
				cols++;
				kept += c.at(x + 0.5, z + 0.5, stream) != null ? 1 : 0;
				old += c.at(x + 0.5, z + 0.5) != null ? 1 : 0;
				byPond += c.at(x + 0.5, z + 0.5, pond) != null ? 1 : 0;
			}
		}
		say(String.format(java.util.Locale.ROOT, "  a stream 2 wide slanting across a lattice 4 apart: its current read at %d of %d columns (every point voting: %d; beside a pond: %d)",
				kept, cols, old, byPond));
		check(kept >= 0.85 * cols && old < 0.6 * cols && byPond == old,
				"a stream narrower than Ranges' lattice keeps its current along it (its dry banks don't outvote it); beside a pond, as before");
	}

	/** (not one of motes.rs's tests) Ranges' current is read from the first lattice heard round a column. */
	static void currentsKeepTheirFirstLattice() {
		Motes.Currents c = new Motes.Currents();
		List<float[]> east = new ArrayList<>(), north = new ArrayList<>();
		for (int k = 0; k < 9; k++) {
			east.add(new float[] {1.0f, 0.0f, 0.2f});
			north.add(new float[] {0.0f, -1.0f, 0.4f});
		}
		c.hear(new int[] {0, 0}, 4, 3, east);
		c.hear(new int[] {2, 2}, 4, 3, north);
		float[] at = c.at(4.2, 4.7);
		List<float[]> dry = new ArrayList<>();
		for (int k = 0; k < 9; k++) {
			dry.add(null);
		}
		c.hear(new int[] {100, 100}, 4, 3, dry);
		check(at != null && Math.abs(at[0] - 1.0f) < 1e-6f && Math.abs(at[2] - 0.2f) < 1e-6f && c.at(104.0, 104.0) == null && c.at(60.0, 60.0) == null,
				"Ranges' current: a column reads the first lattice heard round it; off a stream, or nothing heard, none");
	}

	/** beach.rs finds_fade_in_rather_than_pop_in, for BeachFinds */
	static void findsFadeIn() {
		BeachFinds.Plain f = new BeachFinds.Plain(new double[] {0.5, 63.0, 0.5}, Sprites.BEACH_FROM, new float[] {1.0f, 1.0f, 1.0f}, 0.25f, 0.0f, 1.0f);
		float a10 = alpha(f, 10.0), a38 = alpha(f, 38.0), a43 = alpha(f, 43.5), a50 = alpha(f, 50.0);
		check(a10 == 1.0f && a38 > 0.3f && a38 < 0.7f && a43 < 0.1f && a50 == 0.0f,
				String.format(Locale.ROOT, "beach finds fade in rather than pop in: %.2f at 10 blocks, %.2f at 38, %.2f at 43.5, %.2f at 50", a10, a38, a43, a50));
	}

	private static float alpha(BeachFinds.Plain f, double d) {
		List<Drawn> out = new ArrayList<>();
		BeachFinds.draw(List.of(f), new double[] {0.5 + d, 63.0, 0.5}, out);
		return out.isEmpty() ? 0.0f : out.get(0).color[3];
	}
}
