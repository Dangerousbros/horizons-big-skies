package horizons.bigskies.headless;

import horizons.bigskies.land.SkyLand;
import horizons.bigskies.sim.Climate;
import horizons.bigskies.sim.Land;
import horizons.bigskies.sim.Raster;
import horizons.bigskies.sim.Regime;
import horizons.bigskies.sim.Sim;
import horizons.bigskies.world.LandAsk;
import horizons.bigskies.world.LandCell;
import horizons.bigskies.world.LandGrid;
import horizons.bigskies.world.LandVent;
import java.util.ArrayList;
import java.util.List;
import java.util.function.IntFunction;

/**
 * The land under the sky ({@link SkyLand}) checked as the Rust checks it: the tests of {@code skies/mod/src/land.rs},
 * the same names and the same assertions. {@link #run} prints a line a test and says whether all passed.
 */
public final class LandCheck {
	private LandCheck() {}

	/** A failed assertion, with the Rust test's words. */
	private static final class Failed extends RuntimeException {
		Failed(String why) {
			super(why, null, false, false);
		}
	}

	private interface Test {
		void run();
	}

	private static void check(boolean ok, String why) {
		if (!ok) {
			throw new Failed(why);
		}
	}

	private static void checkEq(long left, long right, String why) {
		if (left != right) {
			throw new Failed(why + " (left " + left + ", right " + right + ")");
		}
	}

	/** Runs every test; true if all passed. */
	public static boolean run() {
		Object[][] tests = {
			{"a_floor_word_holds_its_parts", (Test) LandCheck::aFloorWordHoldsItsParts},
			{"fog_lies_deeper_in_a_deep_valley_than_on_a_plain", (Test) LandCheck::fogLiesDeeperInADeepValleyThanOnAPlain},
			{"sea_fog_needs_a_cold_sea", (Test) LandCheck::seaFogNeedsAColdSea},
			{"the_nearest_vents_are_drawn", (Test) LandCheck::theNearestVentsAreDrawn},
			{"a_windward_slope_clouds_over_and_its_lee_clears", (Test) LandCheck::aWindwardSlopeCloudsOverAndItsLeeClears},
			{"the_arid_country_stays_clear", (Test) LandCheck::theAridCountryStaysClear},
			{"mist_and_sea_fog_follow_the_weather", (Test) LandCheck::mistAndSeaFogFollowTheWeather},
		};
		boolean all = true;
		for (Object[] t : tests) {
			String name = (String) t[0];
			try {
				((Test) t[1]).run();
				System.out.println("  ok " + name);
			} catch (Throwable e) {
				all = false;
				String why = e instanceof Failed ? e.getMessage() : e.toString();
				System.out.println("  FAILED " + name + ": " + why);
			}
		}
		return all;
	}

	/** A cell with the fields the tests name, the rest 0 (Rust's {@code ..Default::default()}). */
	private static LandCell cell(float low, float mean, float high, float sea, float temperature, float wetness, float snowLine,
			float arid) {
		return new LandCell(low, mean, high, sea, 0.0f, temperature, wetness, snowLine, arid);
	}

	private interface CellAt {
		LandCell at(int i, int j);
	}

	private static LandGrid grid(CellAt f) {
		int n = SkyLand.FLOOR_N;
		List<LandCell> cells = new ArrayList<>(n * n);
		for (int k = 0; k < n * n; k++) {
			cells.add(f.at(k % n, k / n));
		}
		return new LandGrid(-4096, -4096, SkyLand.FLOOR_CELL, SkyLand.FLOOR_N, cells);
	}

	private static void aFloorWordHoldsItsParts() {
		int w = SkyLand.floorWord(140.0f, 37.0f, 0.5f, 1.0f);
		checkEq(w & 0xfff, 204, "w & 0xfff");
		checkEq(w >>> 12 & 0xff, 37, "w >> 12 & 0xff");
		checkEq(w >>> 20 & 63, 32, "w >> 20 & 63");
		checkEq(w >>> 26, 63, "w >> 26");
	}

	private static void fogLiesDeeperInADeepValleyThanOnAPlain() {
		// a trough running north-south down the middle, floor 140, walls 260; a plain elsewhere at 70
		LandGrid g = grid((i, j) -> {
			int d = Math.abs(i - 32);
			float low, mean;
			if (d <= 1) {
				low = 140.0f;
				mean = 150.0f;
			} else if (d < 8) {
				low = 260.0f;
				mean = 260.0f;
			} else {
				low = 70.0f;
				mean = 72.0f;
			}
			return cell(low, mean, mean + 5.0f, 0.0f, 0.7f, 0.6f, 200.0f, 0.0f);
		});
		int[] out = new int[SkyLand.FLOORS_WORDS];
		SkyLand.writeFloors(out, 0, g, 0.0f, 0.0f);
		int trough = out[SkyLand.FLOORS_HEAD + 32 * SkyLand.FLOOR_N + 32];
		int plain = out[SkyLand.FLOORS_HEAD + 32 * SkyLand.FLOOR_N + 50];
		checkEq(trough & 0xfff, 204, "the trough's floor, 140");
		check((trough >>> 12 & 0xff) >= 40, "deep fog in the trough: " + (trough >>> 12 & 0xff));
		check((plain >>> 12 & 0xff) <= 8, "a thin layer on the plain: " + (plain >>> 12 & 0xff));
		check((trough >>> 20 & 63) > (plain >>> 20 & 63), "mist in the trough, not on the plain");
		check(Float.intBitsToFloat(out[6]) >= 180.0f && Float.intBitsToFloat(out[7]) <= 60.0f,
				"assertion failed: f32::from_bits(out[6]) >= 180.0 && f32::from_bits(out[7]) <= 60.0");
	}

	private static LandGrid coast(float t) {
		return grid((i, j) -> {
			float sea = i < 32 ? 1.0f : 0.0f;
			return cell(sea > 0.0f ? 63.0f : 70.0f, 70.0f, 75.0f, sea, t, 0.0f, 200.0f, 0.0f);
		});
	}

	private static void seaFogNeedsAColdSea() {
		float[] temps = {0.2f, 1.2f};
		boolean[] fogs = {true, false};
		for (int k = 0; k < 2; k++) {
			float t = temps[k];
			boolean fog = fogs[k];
			int[] out = new int[SkyLand.FLOORS_WORDS];
			SkyLand.writeFloors(out, 0, coast(t), 1.0f, 0.0f);
			int sea = out[SkyLand.FLOORS_HEAD + 32 * SkyLand.FLOOR_N + 20] >>> 26;
			int shore = out[SkyLand.FLOORS_HEAD + 32 * SkyLand.FLOOR_N + 33] >>> 26;
			check(sea > 40 == fog, "sea at temperature " + t + ": " + sea);
			check(shore > 10 == fog, "shore at temperature " + t + ": " + shore);
		}
	}

	private static void theNearestVentsAreDrawn() {
		List<LandVent> vents = new ArrayList<>();
		for (int k = 0; k < 40; k++) {
			vents.add(new LandVent(k * 200.0f, 80.0f, 0.0f, 1, 0, 3.0f, 0.5f));
		}
		int[] out = new int[SkyLand.VENTS_WORDS];
		SkyLand.writeVents(out, 0, vents, 0.0, 0.0);
		checkEq(out[0], SkyLand.VENTS_MAX, "out[0] as usize == VENTS_MAX");
		check(Float.intBitsToFloat(out[4]) == 0.0f, "f32::from_bits(out[4]) == 0.0: " + Float.intBitsToFloat(out[4]));
		float last = Float.intBitsToFloat(out[4 + (SkyLand.VENTS_MAX - 1) * SkyLand.VENT_WORDS]);
		check(last == (SkyLand.VENTS_MAX - 1) * 200.0f, "the last vent drawn at x " + (SkyLand.VENTS_MAX - 1) * 200.0f + ": " + last);
		check(Float.intBitsToFloat(out[4 + 5]) == 0.5f, "f32::from_bits(out[4 + 5]) == 0.5: " + Float.intBitsToFloat(out[4 + 5]));
	}

	/**
	 * The sky over a range lying north-south across a westerly: a band of 2 km cells 300 high in the middle of a plain
	 * at 70, on a grey, damp day with no systems about. Gives (cover, base, precip, freezing level) of a column.
	 */
	private static IntFunction<float[]> skyOverARange(boolean arid) {
		int n = Sim.CLIMATE_N;
		Sim sim = new Sim(11);
		sim.systems.clear();
		sim.regimeFix = Regime.OVERCAST;
		sim.windFix = new float[] {0.0f, 8.0f}; // blowing toward +x: from the west
		sim.convection = 0.5f;
		double o = -(double) n * Sim.CLIMATE_CELL / 2.0;
		float wet = arid ? 0.05f : 0.85f;
		float[][] air = new float[n * n][];
		for (int k = 0; k < n * n; k++) {
			air[k] = new float[] {0.8f, wet, 0.0f};
		}
		Climate c = new Climate(o, o, air, new Land[0]);
		LandAsk ask = SkyLand.climateAsk(o, o);
		List<LandCell> cells = new ArrayList<>(n * n);
		for (int k = 0; k < n * n; k++) {
			int i = k % n - n / 2;
			float high = i >= 0 && i <= 1 ? 300.0f : 70.0f;
			cells.add(cell(65.0f, high - 10.0f, high, 0.0f, 0.8f, wet, 230.0f, arid ? 1.0f : 0.0f));
		}
		LandGrid g = new LandGrid(ask.cornerX(), ask.cornerZ(), ask.size(), n, cells);
		check(SkyLand.applyClimate(c, g), "assertion failed: apply_climate(&mut c, &g)");
		sim.climate = c;
		int[] words = new int[Sim.DATA];
		Raster r = sim.rasterBegin(0.0, 0.0);
		while (!sim.rasterRows(r, 16, 0.0f, words)) {
			// (a band of rows a call)
		}
		return gi -> {
			// the grid cell gi along the row through the middle (x from the raster's corner)
			int k = (Sim.G / 2 * Sim.G + gi) * 4;
			float cov = (words[k] & 0xff) / 255.0f;
			float precip = (words[k] >>> 16 & 0xff) / 255.0f;
			float base = words[k + 1] & 0xffff;
			float freeze = (words[k + 3] & 0xffff) - 64.0f;
			return new float[] {cov, base, precip, freeze};
		};
	}

	private static int xToCell(double x) {
		return (int) ((x + Sim.G / 2.0 * Sim.CELL) / Sim.CELL);
	}

	/** Rust's {@code {:?}} of the (f32, f32, f32, f32) tuple. */
	private static String dbg(float[] v) {
		StringBuilder b = new StringBuilder("(");
		for (int i = 0; i < v.length; i++) {
			if (i > 0) {
				b.append(", ");
			}
			b.append(v[i]);
		}
		return b.append(')').toString();
	}

	private static void aWindwardSlopeCloudsOverAndItsLeeClears() {
		IntFunction<float[]> at = skyOverARange(false);
		// the raster's cells are 512 m from x -32768; the range's two climate cells run x 0 to 4096, its windward
		// slope rising from x -2048 (cells 60 to 63 of the raster), its lee falling past x 4096
		float[] windward = at.apply(xToCell(-500.0));
		float[] lee = at.apply(xToCell(6500.0));
		float[] plain = at.apply(xToCell(-14000.0));
		check(windward[0] > plain[0] + 0.1f, "windward " + dbg(windward) + " vs plain " + dbg(plain));
		check(windward[0] > lee[0] + 0.15f, "windward " + dbg(windward) + " vs lee " + dbg(lee));
		check(windward[2] > lee[2], "rain on the windward side: " + dbg(windward) + " vs lee " + dbg(lee));
		check(windward[1] < plain[1] - 200.0f, "cloud down on the windward slopes: " + dbg(windward) + " vs plain " + dbg(plain));
		// the freezing level follows the land's snow line (230), not the air's warmth (0.8 freezes about y 214 + shift)
		check(Math.abs(windward[3] - 205.0f) < 40.0f, "freezing level " + dbg(windward));
	}

	private static void theAridCountryStaysClear() {
		IntFunction<float[]> wet = skyOverARange(false);
		IntFunction<float[]> dry = skyOverARange(true);
		int x = xToCell(-14000.0);
		check(dry.apply(x)[0] < 0.3f * wet.apply(x)[0] + 0.01f, "arid " + dbg(dry.apply(x)) + " vs green " + dbg(wet.apply(x)));
	}

	private static void mistAndSeaFogFollowTheWeather() {
		check(SkyLand.mistAmount(0.9f, 0.5f, 0.8f, 2.0f) > 0.5f, "assertion failed: mist_amount(0.9, 0.5, 0.8, 2.0) > 0.5");
		check(SkyLand.mistAmount(0.3f, 0.5f, 0.8f, 2.0f) < 0.01f, "dry air holds none");
		check(SkyLand.mistAmount(0.9f, 0.5f, 0.8f, 16.0f) < 0.01f, "a gale blows it away");
		int foggy = 0;
		for (long d = 0; d < 300; d++) {
			if (SkyLand.seaFogAmount(d, 7, Regime.FAIR, 0.1f, 2.0f) > 0.0f) {
				foggy++;
			}
		}
		check(foggy >= 60 && foggy < 140, "about a day in three: " + foggy + " of 300");
		check(SkyLand.seaFogAmount(3, 7, Regime.THUNDERY, 0.1f, 2.0f) == 0.0f,
				"assertion failed: sea_fog_amount(3, 7, sim::Regime::Thundery, 0.1, 2.0) == 0.0");
	}
}
