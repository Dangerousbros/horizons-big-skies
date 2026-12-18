package horizons.bigskies.headless;

import horizons.bigskies.sim.Climate;
import horizons.bigskies.sim.Land;
import horizons.bigskies.sim.Noise;
import horizons.bigskies.sim.Regime;
import horizons.bigskies.sim.Sample;
import horizons.bigskies.sim.Sim;
import horizons.bigskies.sim.SimSystem;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;

/**
 * The simulation against the Rust: the same scripts as the Rust probe ({@code java/big-skies/rust-probe/main.rs}, which
 * runs the mod's own {@code sim.rs} and {@code noise.rs}), printed the same way (every float as its bits), compared line
 * by line with the probe's output ({@code sim_golden.txt}). Every line must be identical: no tolerances. (The probe
 * pins the C library's sine, cosine and arc tangent to fdlibm, which Java's StrictMath gives: see its README.)
 *
 * <p>The scripts: the clouds' noise volume, hashed; then seven runs (seeds, starts on the game clock, no climate, a
 * made-up biome climate, or one with Ranges' land too, time-lapse, held regimes and a held wind), each one game day of ticks
 * stepped as lib.rs steps them, with the systems, regimes, wind, the sky over the player, the freezing level and the
 * lightning printed every 2000 ticks, and the whole grid drawn and hashed every 8000.
 */
final class SimCheck {
	private SimCheck() {}

	static void run() throws IOException {
		HeadlessCheck.say("Simulation against the Rust (sim.rs, noise.rs; golden from rust-probe):");
		String[] golden = HeadlessCheck.resource("sim_golden.txt").replace("\r\n", "\n").strip().split("\n");
		long t0 = System.nanoTime();
		List<String> mine = script();
		long ms = (System.nanoTime() - t0) / 1_000_000;
		int same = 0;
		int firstDiff = -1;
		int n = Math.min(golden.length, mine.size());
		for (int i = 0; i < n; i++) {
			if (golden[i].equals(mine.get(i))) {
				same++;
			} else if (firstDiff < 0) {
				firstDiff = i;
			}
		}
		HeadlessCheck.say("        " + same + " of " + golden.length + " golden lines identical (Java made " + mine.size()
				+ " lines in " + ms + " ms)");
		if (firstDiff >= 0) {
			HeadlessCheck.say("        first difference, line " + (firstDiff + 1) + ":");
			HeadlessCheck.say("          rust: " + golden[firstDiff]);
			HeadlessCheck.say("          java: " + mine.get(firstDiff));
		}
		HeadlessCheck.check(golden.length > 0 && golden[0].equals(mine.get(0)), "noise volume: the same words as Rust's");
		HeadlessCheck.check(same == golden.length && mine.size() == golden.length,
				"weather: seven game days, every system, sample and grid bit for bit as Rust's");
	}

	private static String fnv(int[] words) {
		long h = 0xcbf2_9ce4_8422_2325L;
		for (int w : words) {
			for (int k = 0; k < 4; k++) {
				h ^= (w >>> (8 * k)) & 0xff;
				h *= 0x0000_0100_0000_01b3L;
			}
		}
		return String.format("%016x", h);
	}

	private static String b32(float v) {
		return String.format("%08x", Float.floatToRawIntBits(v));
	}

	private static String b64(double v) {
		return String.format("%016x", Double.doubleToRawLongBits(v));
	}

	/** lib.rs's {@code convection}, from the game clock. */
	private static float convection(long dayTime) {
		float f = (float) (dayTime % 24000) / 24000.0f;
		return f < 0.62f ? Noise.smooth(0.04f, 0.3f, f) * (1.0f - Noise.smooth(0.48f, 0.62f, f)) : 0.0f;
	}

	private static final List<String> NAMES = List.of("minecraft:plains", "minecraft:jungle", "minecraft:desert", "minecraft:deep_ocean",
		"minecraft:snowy_slopes", "minecraft:taiga");
	private static final float[] TEMPERATURES = {0.8f, 0.95f, 2.0f, 0.5f, -0.3f, 0.25f};
	private static final float[] DOWNFALLS = {0.4f, 0.9f, 0.0f, 0.5f, 0.9f, 0.8f};

	/** The probe's made-up world: patches of six biomes, some columns unknown (null), one index the answer doesn't name. */
	private static Integer[] columns() {
		int n = Sim.CLIMATE_N;
		Integer[] c = new Integer[n * n];
		for (int j = 0; j < n; j++) {
			for (int i = 0; i < n; i++) {
				c[j * n + i] = (i * 7 + j * 3) % 23 == 0 ? null : (Integer) ((i + j * 5) % 31 == 0 ? 9 : ((i / 6) + (j / 5) * 2) % 6);
			}
		}
		return c;
	}

	private static Climate climate(int variant, double px, double pz) {
		if (variant == 0) {
			return new Climate();
		}
		double half = Sim.CLIMATE_CELL * (double) Sim.CLIMATE_N / 2.0;
		Integer[] cols = columns();
		Climate c = Climate.fromAnswer(px - half, pz - half, NAMES, TEMPERATURES, DOWNFALLS, cols);
		if (variant == 2) {
			int n = Sim.CLIMATE_N;
			Land[] land = new Land[n * n];
			for (int k = 0; k < n * n; k++) {
				int i = k % n;
				int j = k / n;
				if ((i * 5 + j) % 29 == 0) {
					continue;
				}
				float mean = 62.0f + (float) ((i * 7 + j * 13) % 50) * 3.0f;
				float arid = cols[k] == null ? 0.0f : cols[k] == 2 ? 1.0f : cols[k] == 0 ? 0.25f : 0.0f;
				land[k] = new Land(mean, mean + (float) ((i * 3 + j * 5) % 20) * 9.0f, 180.0f + (float) ((i + j) % 12) * 12.0f, arid);
			}
			c.land = land;
		}
		return c;
	}

	private record Run(int seed, long dayTime, int climate, double px, double pz, float speed, Regime regimeFix, float[] windFix) {}

	private static void checkpoint(List<String> out, Sim sim, int tick, double px, double pz) {
		out.add("t " + tick + " time " + b64(sim.time) + " real " + b64(sim.real) + " drift " + b64(sim.driftX) + " "
				+ b64(sim.driftZ) + " rng " + String.format("%08x", sim.rng.state) + " systems " + sim.systems.size() + " empty "
				+ (sim.emptyAround(px, pz) ? 1 : 0));
		for (SimSystem s : sim.systems) {
			out.add("  s " + s.kind.ordinal() + " " + b64(s.x) + " " + b64(s.z) + " " + b32(s.r) + " " + b32(s.age) + " " + b32(s.life)
					+ " " + String.format("%08x", s.seed));
		}
		Sim.Regimes r = sim.regimes();
		float[] w = sim.wind();
		float[] bg = sim.background();
		out.add("  regimes " + r.today().label() + " " + r.tomorrow().label() + " " + b32(r.f()) + " wind " + b32(w[0]) + " "
				+ b32(w[1]) + " background " + b32(bg[0]) + " " + b32(bg[1]));
		Sample s = sim.at(px, pz);
		out.add("  at " + b32(s.cov) + " " + b32(s.base) + " " + b32(s.top) + " " + b32(s.precip) + " " + b32(s.storm) + " "
				+ b32(s.high) + " " + b32(s.highY) + " " + b32(s.layered));
		float[] air = sim.air(px, pz);
		out.add("  freezing " + b32(sim.freezingLevel(px, pz)) + " humidity " + b32(sim.humidity(px, pz)) + " air "
				+ b32(air[0]) + " " + b32(air[1]));
		if (sim.strike != null) {
			out.add("  strike " + b64(sim.strike.x()) + " " + b64(sim.strike.z()) + " " + b64(sim.strike.at()) + " "
					+ String.format("%08x", sim.strike.seed()) + " thunder " + sim.thunder.size());
		} else {
			out.add("  strike none thunder " + sim.thunder.size());
		}
	}

	private static void raster(List<String> out, Sim sim, double px, double pz) {
		int[] words = new int[Sim.DATA];
		var r = sim.rasterBegin(px, pz);
		int passes = 0;
		while (!sim.rasterRows(r, 16, 0.3f, words)) {
			passes++;
		}
		StringBuilder tail = new StringBuilder("  tail");
		for (int k = 0; k < Sim.TAIL; k++) {
			tail.append(' ').append(String.format("%08x", words[Sim.WORDS + k]));
		}
		out.add("  raster " + b64(r.originX) + " " + b64(r.originZ) + " " + (passes + 1) + " hash " + fnv(words));
		out.add(tail.toString());
	}

	static List<String> script() {
		List<String> out = new ArrayList<>();
		out.add("noise " + fnv(Noise.volume(0x5C1E_5C1E)));
		Run[] runs = {
			new Run(1, 0, 0, 0.0, 0.0, 1.0f, null, null),
			new Run(42, 30000, 1, 1000.0, -2000.0, 1.0f, null, null),
			new Run(0x5EED_5C1E, 54000, 2, -5000.0, 3000.0, 2.0f, null, null),
			new Run(20261112, 12000, 1, 0.0, 0.0, 1.0f, Regime.THUNDERY, null),
			new Run(7, 78000, 2, 20000.0, 20000.0, 1.0f, null, null),
			new Run(99, 40000, 2, 3000.0, 0.0, 1.0f, Regime.RAINY, null),
			new Run(0xDEAD_BEEF, 100000, 1, 0.0, -9000.0, 0.5f, Regime.OVERCAST, new float[] {1.0f, 7.5f}),
		};
		for (Run run : runs) {
			out.add("run seed " + String.format("%08x", run.seed()) + " day_time " + run.dayTime() + " climate " + run.climate());
			Sim sim = new Sim(run.seed());
			double px = run.px();
			double pz = run.pz();
			long dayTime = run.dayTime();
			sim.speed = run.speed();
			sim.regimeFix = run.regimeFix();
			sim.windFix = run.windFix();
			sim.day = (double) dayTime / 24000.0;
			sim.convection = convection(dayTime);
			sim.climate = climate(run.climate(), px, pz);
			Climate.Centre centre = sim.climate.centre();
			if (centre != null) {
				out.add("  centre " + b64(centre.x()) + " " + b64(centre.z()));
			}
			sim.populate(px, pz);
			for (int tick = 0; tick <= 24000; tick++) {
				if (tick > 0) {
					dayTime += 1;
					px += 0.25;
					pz -= 0.1;
					sim.day = (double) dayTime / 24000.0;
					sim.convection = convection(dayTime);
					sim.step(0.05f, px, pz);
				}
				if (tick % 2000 == 0) {
					checkpoint(out, sim, tick, px, pz);
				}
				if (tick % 8000 == 0) {
					raster(out, sim, px, pz);
				}
			}
		}
		return out;
	}
}
