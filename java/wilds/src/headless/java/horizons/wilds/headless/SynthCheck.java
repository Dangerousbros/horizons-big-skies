package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.say;

import horizons.wilds.audio.Bank;
import horizons.wilds.audio.BankFiles;
import horizons.wilds.audio.Sampler;
import horizons.wilds.audio.Soundscape;
import horizons.wilds.audio.Synth;
import horizons.wilds.audio.Synth.Birdsong;
import horizons.wilds.audio.Synth.Cave;
import horizons.wilds.audio.Synth.Scene;
import horizons.wilds.audio.Synth.WaterBeds;
import horizons.wilds.audio.Synth.Wet;
import horizons.wilds.client.audio.Echo;
import horizons.wilds.env.Env;
import horizons.wilds.env.Habitat;
import horizons.wilds.env.Rivers;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.Consumer;
import java.util.function.Function;

/**
 * synth.rs's tests (Synth), heard through a stand-in engine ({@link MixSim}: the real recordings, each voice's gain,
 * pan, air and send as the soundscape sets them each tick, and a model of the Rust's echo) at 48 kHz, as the Rust's
 * tests rendered them. The loudness checks keep the Rust's numbers: the levels it measured ({@code was}) and its
 * margins, so the Java mix (its gains stepped once a tick, the soft edge estimated) is held to the Rust's loudness.
 *
 * <p>The limiter's two tests are {@link LimiterCheck}'s. Left out, as they test what Java doesn't have: the
 * echo never bending pitch (a test of the Rust's comb DSP; here the size handed to the engine moves only in steps, which
 * is checked), the cave river's WAV (an ignored test), and the echo's cost on the audio thread (the mix's cost per tick
 * is checked instead).
 */
final class SynthCheck {
	private SynthCheck() {
	}

	static final float RATE = 48_000.0f;
	static final float TICK = 0.05f;
	static final int FRAMES = (int) (RATE * TICK);

	static void run() {
		long started = System.nanoTime();
		everyRecordingIsThereAndDecodes();
		silenceWhenTheMasterIsDown();
		eachLayerMakesASoundOfItsOwn();
		eachCaveSoundsItsOwn();
		noDripsInADryCave();
		theEchoRingsAsLongAsTheRoomIsBig();
		aCavesDripsAreNeverInOneEar();
		aRiverUnderTheRockRushesByHowMuchAndHowNear();
		aCopperCavesVentsHissFromWhereTheyAre();
		aVentBurstsLouderAndSlagBubblesLow();
		aForestIsHeardAndNeverClips();
		everythingAtOnceStillFits();
		aStrongWindIsHeldDownAndABreezeLeftAlone();
		aStormOnTheBeachSitsALittleAboveAWindyOne();
		thePackLayersAreBalancedWithTheRest();
		noBedWithVoicesRepeatsWithin45Seconds();
		insectsComeInBurstsAndTheDryCountrySoundsApart();
		aGeyserBurstsOnceAsItErupts();
		theDefaultPlaysAsTheOldTwentyPercent();
		flyingRushesWithTheSpeedAndLeavesTheLandBelow();
		aSourceKeepsItsPlaceAsTheHeadTurns();
		eachRiverPlaysInTheBedsOfItsSize();
		aBigFallIsPlainAndACascadeSplashes();
		theBlocksAloneGiveEachRiverItsBeds();
		underWaterIsDullerThanAbove();
		theMixKeepsUp();
		say(String.format(Locale.ROOT, "  (the soundscape's checks took %.1f s)", (System.nanoTime() - started) / 1e9));
	}

	// ---- listening ----------------------------------------------------------------------------------------------------

	static Scene scene(Consumer<Scene> f) {
		Scene s = new Scene();
		f.accept(s);
		return s;
	}

	static Scene with(Scene base, Consumer<Scene> f) {
		Scene s = base.copy();
		f.accept(s);
		return s;
	}

	/** The scene with nothing in it, as the Rust's tests' {@code quiet}. */
	static Scene quiet() {
		return scene(s -> {
			s.master = 1.0f;
			s.temp = 0.6f;
			s.right = new float[]{1.0f, 0.0f};
		});
	}

	/** {@code seconds} of a new synth heading for {@code scene}, left and right by turns (the Rust's {@code play}). */
	static float[] play(Scene scene, float seconds) {
		return play(new Synth(), new MixSim(RATE, true), scene, seconds);
	}

	/**
	 * (Heard as the Rust's tests heard it, {@code sim.unclamped}: at a master of 1, two and a half times the settings'
	 * most, where the Rust's soft edge held the peaks down and its limiter never came in. The engine's mix is linear, so
	 * there the Java limiter would: these checks of the mix's balance hear it without, and {@link LimiterCheck} checks
	 * the limiter.)
	 */
	static float[] play(Synth synth, MixSim sim, Scene scene, float seconds) {
		if (sim.unclamped) {
			synth.limiter().unlimited(true);
		}
		int ticks = Math.round(seconds / TICK);
		float[] out = new float[ticks * FRAMES * 2];
		synth.set(scene);
		for (int t = 0; t < ticks; t++) {
			synth.play(TICK, sim);
			sim.render(out, t * FRAMES, FRAMES);
		}
		return out;
	}

	static float rms(float[] s, int from) {
		return rms(s, from, s.length);
	}

	static float rms(float[] s, int from, int to) {
		double sum = 0.0;
		for (int i = from; i < to; i++) {
			sum += (double) s[i] * s[i];
		}
		return (float) Math.sqrt(sum / Math.max(to - from, 1));
	}

	static float peak(float[] s) {
		float m = 0.0f;
		for (float v : s) {
			m = Math.max(m, Math.abs(v));
		}
		return m;
	}

	static boolean finite(float[] s) {
		for (float v : s) {
			if (!Float.isFinite(v)) {
				return false;
			}
		}
		return true;
	}

	/** Each ear's energy from {@code from} (an index into the interleaved samples). */
	static float[] energy(float[] out, int from) {
		double l = 0.0, r = 0.0;
		for (int i = from; i + 1 < out.length; i += 2) {
			l += (double) out[i] * out[i];
			r += (double) out[i + 1] * out[i + 1];
		}
		return new float[]{(float) l, (float) r};
	}

	static float db(float a, float b) {
		return 20.0f * (float) Math.log10(a / b);
	}

	static String f(String format, Object... args) {
		return String.format(Locale.ROOT, format, args);
	}

	// ---- the checks ---------------------------------------------------------------------------------------------------

	/** every_recording_decodes_and_is_credited (the rest is BankCheck's): the mix finds every bed and every pool it plays. */
	private static void everyRecordingIsThereAndDecodes() {
		Bank bank = Bank.get();
		List<String> missing = new ArrayList<>();
		for (String name : Synth.BEDS) {
			Integer i = bank.find(name);
			if (i == null || bank.clips[i].shot) {
				missing.add(name);
			}
		}
		for (String name : Synth.POOLS) {
			if (bank.takes(name).length == 0) {
				missing.add(name);
			}
		}
		check(missing.isEmpty(), "the mix finds every bed and one-shot it plays " + missing);
		// (and the beds decode to the loudness the mix's estimate counts on: tools/sounds.py's -24 dBFS)
		float[] levels = new float[3];
		String[] some = {"wind_alpine", "brook", "songbirds"};
		for (int i = 0; i < some.length; i++) {
			short[] pcm = MixSim.Pcm.of(some[i]);
			double sum = 0.0;
			for (short s : pcm) {
				sum += (s / 32_768.0) * (s / 32_768.0);
			}
			levels[i] = (float) Math.sqrt(sum / pcm.length);
		}
		boolean near = true;
		for (float l : levels) {
			near &= Math.abs(db(l, Synth.BED_RMS)) < 1.5f;
		}
		check(near, f("the beds decode at about -24 dBFS RMS (%s: %.1f, %.1f, %.1f dBFS)", String.join(", ", some),
				20 * Math.log10(levels[0]), 20 * Math.log10(levels[1]), 20 * Math.log10(levels[2])));
	}

	static Scene forest() {
		return scene(s -> {
			s.master = 1.0f;
			s.wind = 0.35f;
			s.gust = 0.5f;
			s.leaves = 0.8f;
			s.birds = 1.0f;
			s.temp = 0.5f;
			s.right = new float[]{1.0f, 0.0f};
		});
	}

	private static void silenceWhenTheMasterIsDown() {
		MixSim sim = new MixSim(RATE, true);
		float[] out = play(new Synth(), sim, with(forest(), s -> s.master = 0.0f), 2.0f);
		check(peak(out) == 0.0f && sim.voices.isEmpty(), "silence (and no voice) when the master is down");
	}

	private static void eachLayerMakesASoundOfItsOwn() {
		Scene quiet = quiet();
		check(rms(play(quiet, 3.0f), 0) < 1e-5f, "nothing plays in a quiet scene");
		Object[][] layers = {
				{"wind", (Consumer<Scene>) s -> { s.wind = 0.6f; s.gust = 0.6f; }},
				{"leaves", (Consumer<Scene>) s -> { s.wind = 0.6f; s.gust = 0.8f; s.leaves = 1.0f; }},
				{"blizzard", (Consumer<Scene>) s -> s.blizzard = 0.8f},
				{"brook", (Consumer<Scene>) s -> s.brook = 0.8f},
				{"falls", (Consumer<Scene>) s -> s.falls = 0.8f},
				{"falls far off", (Consumer<Scene>) s -> s.falls = 0.15f},
				{"shore", (Consumer<Scene>) s -> s.shore = 0.8f},
				{"crickets", (Consumer<Scene>) s -> s.crickets = 0.8f},
				{"crickets in the jungle", (Consumer<Scene>) s -> { s.crickets = 0.8f; s.birdsong = Birdsong.JUNGLE; }},
				{"cicadas", (Consumer<Scene>) s -> s.cicadas = 0.8f},
				{"frogs", (Consumer<Scene>) s -> s.frogs = 0.8f},
				{"cave", (Consumer<Scene>) s -> { s.enclosed = 1.0f; s.drips = 1.0f; }},
				{"river", (Consumer<Scene>) s -> s.river = 0.8f},
				{"a stream babbling", (Consumer<Scene>) s -> s.babble = 0.8f},
				{"a river rushing", (Consumer<Scene>) s -> s.rush = 0.8f},
				{"a big waterfall", (Consumer<Scene>) s -> { s.falls = 0.8f; s.fallsBig = 1.0f; }},
				{"surf", (Consumer<Scene>) s -> s.surf = 0.8f},
				{"the sea in a storm", (Consumer<Scene>) s -> s.stormSurf = 0.8f},
				{"springs", (Consumer<Scene>) s -> s.springs = 0.8f},
				{"geyser", (Consumer<Scene>) s -> s.geyser = 0.8f},
				{"ice", (Consumer<Scene>) s -> s.creak = 1.0f},
				{"rain on leaves", (Consumer<Scene>) s -> s.patterLeaves = 0.8f},
				{"rain on rock", (Consumer<Scene>) s -> s.patterRock = 0.8f},
				{"woodland birds", (Consumer<Scene>) s -> s.birds = 0.8f},
				{"a dawn chorus", (Consumer<Scene>) s -> { s.birds = 0.8f; s.dawn = 1.0f; }},
				{"ducks", (Consumer<Scene>) s -> { s.birds = 0.8f; s.shore = 0.6f; }},
				{"owls", (Consumer<Scene>) s -> s.owls = 1.0f},
				{"drips", (Consumer<Scene>) s -> s.drips = 1.0f},
				{"a mountain stream", (Consumer<Scene>) s -> { s.brook = 0.8f; s.howl = 1.0f; }},
				{"open country's birds", (Consumer<Scene>) s -> { s.birds = 0.8f; s.birdsong = Birdsong.OPEN; }},
				{"northern birds", (Consumer<Scene>) s -> { s.birds = 0.8f; s.birdsong = Birdsong.NORTHERN; }},
				{"jungle birds", (Consumer<Scene>) s -> { s.birds = 0.8f; s.birdsong = Birdsong.JUNGLE; }},
				{"gulls", (Consumer<Scene>) s -> { s.birds = 0.8f; s.birdsong = Birdsong.COAST; }},
				{"the desert's still air", (Consumer<Scene>) s -> s.birdsong = Birdsong.DESERT},
				{"sand on the wind", (Consumer<Scene>) s -> { s.wind = 0.6f; s.gust = 0.6f; s.birdsong = Birdsong.DESERT; }},
				{"a cricket in the desert", (Consumer<Scene>) s -> { s.crickets = 0.8f; s.birdsong = Birdsong.DESERT; }},
				{"the savanna's grass", (Consumer<Scene>) s -> { s.wind = 0.6f; s.gust = 0.6f; s.birdsong = Birdsong.SAVANNA; }},
				{"the savanna's day", (Consumer<Scene>) s -> { s.birds = 0.8f; s.birdsong = Birdsong.SAVANNA; }},
				{"the savanna's dusk", (Consumer<Scene>) s -> { s.birds = 0.8f; s.dusk = 1.0f; s.birdsong = Birdsong.SAVANNA; }},
				{"the savanna's night", (Consumer<Scene>) s -> { s.crickets = 0.8f; s.birdsong = Birdsong.SAVANNA; }},
		};
		List<String> silent = new ArrayList<>();
		for (Object[] l : layers) {
			@SuppressWarnings("unchecked")
			Consumer<Scene> c = (Consumer<Scene>) l[1];
			float level = rms(play(with(quiet, c), 8.0f), 48_000 * 2);
			if (!(level > 0.0008f)) {
				silent.add(l[0] + " " + level);
			}
		}
		check(silent.isEmpty(), "each of " + layers.length + " layers makes a sound of its own " + silent);
	}

	/**
	 * James: "each cave biome needs its own soundscape". Deep in each kind of cave (closed in, wet), what plays: the deep
	 * dark the quietest; a crystal cave brighter than a plain one; none louder than twice a plain cave's, none under a
	 * quarter of it; and running water under a roof is the cave river's recording, not the brook's.
	 */
	/**
	 * James, RC3: "underground deserts ... play dripping noises, mute those for underground desert caves including the
	 * oasis". Deep in a dry cave (Ranges' desert caves and oases), with the scene as wet as it can be, the drip beds and
	 * single drips are silent, and no drip-like click comes through at all (not even the caves' room tone, which has
	 * drips in it): a 10 ms window 12 dB over the half second round it, against a dripping cave's. It still has a room
	 * tone of its own.
	 */
	private static void noDripsInADryCave() {
		int[] clicks = new int[2];
		float[] rms = new float[2];
		Cave[] kinds = {Cave.DRIP, Cave.DRY};
		for (int k = 0; k < 2; k++) {
			Cave cave = kinds[k];
			float[] out = play(scene(s -> {
				s.master = 1.0f;
				s.temp = 0.9f;
				s.enclosed = 1.0f;
				s.drips = 1.0f;
				s.right = new float[]{1.0f, 0.0f};
				s.cave = cave;
			}), 70.0f);
			int from = (int) RATE * 2 * 10;
			int w = (int) (RATE / 100.0f);
			int windows = (out.length - from) / 2 / w;
			double[] e = new double[windows];
			double all = 0.0;
			for (int i = 0; i < windows; i++) {
				double sum = 0.0;
				for (int j = 0; j < w; j++) {
					int at = from + 2 * (i * w + j);
					float m = 0.5f * (out[at] + out[at + 1]);
					sum += (double) m * m;
				}
				e[i] = Math.sqrt(sum / w);
				all += sum;
			}
			rms[k] = (float) Math.sqrt(all / ((double) windows * w));
			int last = -100;
			for (int i = 25; i < windows - 25; i++) {
				double[] round = java.util.Arrays.copyOfRange(e, i - 25, i + 25);
				java.util.Arrays.sort(round);
				if (e[i] > 4.0 * round[25] && e[i] > 1e-4 && i - last > 10) {
					clicks[k]++;
					last = i;
				}
			}
			say(f("  cave %-5s rms %.4f, drip-like clicks %d in 60 s", cave, rms[k], clicks[k]));
		}
		check(clicks[0] >= 3 && clicks[1] == 0, f("no drips in a dry cave: %d clicks a minute in dripstone, %d in a desert cave", clicks[0], clicks[1]));
		check(rms[1] > 0.25f * rms[0], f("a dry cave still has its room tone: %.4f (a dripping cave's %.4f)", rms[1], rms[0]));
	}

	private static void eachCaveSoundsItsOwn() {
		Cave[] kinds = Cave.values();
		float[][] got = new float[kinds.length][];
		for (int k = 0; k < kinds.length; k++) {
			Cave cave = kinds[k];
			float[] out = play(scene(s -> {
				s.master = 1.0f;
				s.temp = 0.5f;
				s.enclosed = 1.0f;
				s.drips = 1.0f;
				s.right = new float[]{1.0f, 0.0f};
				s.cave = cave;
			}), 40.0f);
			int from = 48_000 * 2 * 8;
			int n = (out.length - from) / 2;
			double sum = 0.0;
			int crossings = 0;
			float last = 0.0f;
			for (int i = 0; i < n; i++) {
				float m = 0.5f * (out[from + 2 * i] + out[from + 2 * i + 1]);
				sum += (double) m * m;
				if (i > 0 && (last >= 0.0f) != (m >= 0.0f)) {
					crossings++;
				}
				last = m;
			}
			got[k] = new float[]{(float) Math.sqrt(sum / n), (float) crossings / n};
			say(f("  cave %-9s rms %.4f (%.1f dBFS), crossings %.4f", cave, got[k][0], 20 * Math.log10(got[k][0]), got[k][1]));
		}
		float plain = got[Cave.PLAIN.ordinal()][0];
		boolean within = true, darkQuietest = true;
		for (int k = 0; k < kinds.length; k++) {
			within &= got[k][0] > 0.25f * plain && got[k][0] < 2.0f * plain;
			if (kinds[k] != Cave.DARK) {
				darkQuietest &= got[Cave.DARK.ordinal()][0] < got[k][0];
			}
		}
		check(within, "each cave between a quarter and twice a plain cave's loudness");
		check(darkQuietest, "the deep dark the quietest cave");
		check(got[Cave.CRYSTAL.ordinal()][1] > 1.5f * got[Cave.PLAIN.ordinal()][1], "a crystal cave brighter than a plain one");
		boolean apart = true;
		for (int i = 0; i < kinds.length; i++) {
			for (int j = i + 1; j < kinds.length; j++) {
				apart &= Math.abs(Math.log10(got[i][0] / got[j][0])) > 0.01 || Math.abs(got[i][1] - got[j][1]) > 0.002f;
			}
		}
		check(apart, "no two caves alike");
		// running water under a roof: the cave river's, not the brook's
		Function<Float, WaterBeds> water = enclosed -> Synth.waterBeds(scene(s -> {
			s.brook = 0.8f;
			s.enclosed = enclosed;
		}));
		check(water.apply(1.0f).cave.gain > 0.1f && water.apply(1.0f).brook.gain == 0.0f
				&& water.apply(0.0f).cave.gain == 0.0f && water.apply(0.0f).brook.gain > 0.1f, "running water under a roof is the cave river's, in the open the brook's");
	}

	/** The echo's tail (Schroeder's backward integration, -5 to -35 dB, times two) on the Rust's echo, set as {@code e}. */
	private static float tail(Synth.Echoing e) {
		EchoModel r = new EchoModel(RATE);
		r.room(e.scale(), e.ring(), e.dark(), e.pre());
		int n = (int) (RATE * 8.0f);
		List<Double> energy = new ArrayList<>();
		double acc = 0.0;
		float[] o = new float[2];
		for (int i = 0; i < n; i++) {
			r.run(i == 0 ? 1.0f : 0.0f, o);
			acc += (double) o[0] * o[0] + (double) o[1] * o[1];
			if (i % 480 == 479) {
				energy.add(acc);
				acc = 0.0;
			}
		}
		double[] left = new double[energy.size()];
		double s = 0.0;
		for (int i = energy.size() - 1; i >= 0; i--) {
			s += energy.get(i);
			left[i] = s;
		}
		double total = left[0];
		Function<Double, Float> at = dbv -> {
			for (int i = 0; i < left.length; i++) {
				if (10.0 * Math.log10(left[i] / total) < dbv) {
					return i * 0.01f;
				}
			}
			return left.length * 0.01f;
		};
		return 2.0f * (at.apply(-35.0) - at.apply(-5.0));
	}

	private static Synth.Echoing room(float size, float open, float hard) {
		return Synth.Echoing.of(scene(s -> {
			s.roomSize = size;
			s.roomOpen = open;
			s.roomHard = hard;
			s.enclosed = 1.0f - open;
		}));
	}

	/**
	 * James: "a general reverb ... corresponding to the size of the cavern". The echo's tail by the room (on the Rust's
	 * echo, the model): a tunnel short, a hall longer, a great cavern long; a hall of earth shorter than one of rock; out
	 * on the land almost none. The engine's EFX reverb is given the same ring. Moving from a tunnel into a great cavern,
	 * the room glides without a big step, and the size handed to the engine moves only in sets.
	 */
	private static void theEchoRingsAsLongAsTheRoomIsBig() {
		float tunnel = tail(room(6.0f, 0.0f, 1.0f));
		float hall = tail(room(18.0f, 0.0f, 1.0f));
		float cavern = tail(room(46.0f, 0.0f, 1.0f));
		float earth = tail(room(18.0f, 0.0f, 0.15f));
		float outside = tail(room(48.0f, 0.5f, 0.2f));
		float unknown = tail(Synth.Echoing.of(new Scene()));
		say(f("  echo rings: a tunnel %.2f s, a hall of rock %.2f, a great cavern %.2f, a hall of earth %.2f, out on the land %.2f, no room known %.2f",
				tunnel, hall, cavern, earth, outside, unknown));
		check(tunnel < 0.9f && tunnel > 0.3f, "a tunnel rings short: " + tunnel);
		check(hall > 1.3f * tunnel && cavern > 1.5f * hall && cavern > 2.5f, "a hall longer, a great cavern long");
		check(earth < 0.75f * hall, "a hall of earth shorter than one of rock");
		check(outside < 0.6f, "out on the land almost none: " + outside);
		// the engine's reverb: the same ring, the treble dying sooner in earth than in rock, the first echo later the bigger
		StringBuilder efx = new StringBuilder();
		boolean same = true;
		Echo.Reverb[] rs = new Echo.Reverb[4];
		Synth.Echoing[] es = {room(6.0f, 0.0f, 1.0f), room(18.0f, 0.0f, 1.0f), room(46.0f, 0.0f, 1.0f), room(18.0f, 0.0f, 0.15f)};
		for (int i = 0; i < es.length; i++) {
			Synth.Echoing e = es[i];
			rs[i] = Echo.reverb(e.scale(), e.ring(), e.dark(), e.pre());
			same &= Math.abs(rs[i].decayTime() / e.ring() - 1.0f) < 0.01f;
			efx.append(f(" [ring %.2f: decay %.2f s, HF ratio %.2f, reflections %.0f ms, late %.0f ms, density %.2f]", e.ring(),
					rs[i].decayTime(), rs[i].decayHfRatio(), 1000 * rs[i].reflectionsDelay(), 1000 * rs[i].lateReverbDelay(), rs[i].density()));
		}
		say("  EFX:" + efx);
		check(same, "the engine's reverb decays in the room's ring");
		check(rs[3].decayHfRatio() < rs[1].decayHfRatio() && rs[1].decayHfRatio() < 1.0f && rs[3].decayHfRatio() > 0.1f,
				"its treble dies sooner in a hall of earth than in one of rock");
		check(rs[0].reflectionsDelay() < rs[1].reflectionsDelay() && rs[1].reflectionsDelay() < rs[2].reflectionsDelay()
				&& rs[0].density() < rs[2].density(), "a bigger room's first echo later and its tail more spacious");
		// the way from a tunnel into a great cavern, a tick at a time
		Synth.Reverb r = new Synth.Reverb();
		Synth.Echoing from = room(6.0f, 0.0f, 1.0f), to = room(46.0f, 0.0f, 1.0f);
		r.at(from);
		float worst = 0.0f, set = r.set(), smallestSet = Float.MAX_VALUE;
		int sets = 0;
		for (int t = 0; t < 6 * 20; t++) {
			Synth.Echoing was = r.now();
			r.glide(to, TICK);
			worst = Math.max(worst, Math.max(Math.abs(r.now().ring() / was.ring() - 1.0f), Math.abs(r.now().scale() / was.scale() - 1.0f)));
			if (r.set() != set) {
				sets++;
				smallestSet = Math.min(smallestSet, Math.abs(r.set() / set - 1.0f));
				set = r.set();
			}
		}
		say(f("  tunnel to cavern over 6 s: the worst tick's step %.1f%% (the Rust's 64-frame block's under 1%%), the size set %d times",
				100 * worst, sets));
		check(worst < 0.12f && Math.abs(r.now().ring() - to.ring()) < 0.2f * to.ring(), "the room glides a little a tick, and gets there");
		check(sets > 3 && smallestSet > Synth.ROOM_STEP, "the size handed to the engine moves only in steps over " + Synth.ROOM_STEP);
	}

	/**
	 * James: the lush cave's drips "so stereo its like its popping in your ear". Deep in each kind of cave with its drips
	 * and nothing else, over half a minute in 40 ms slices, the sounds as placed (the echo off): no slice with any of the
	 * sound in it is more than 1.7 times as loud in one ear as in the other. And a cave's one-shot, from straight to one
	 * side, is at most 1.65 times as loud in the near ear.
	 */
	private static void aCavesDripsAreNeverInOneEar() {
		float[] lr = Sampler.ears(new float[]{Synth.CAVE_WIDTH, 0.0f}, new float[]{1.0f, 0.0f});
		check(lr[1] / lr[0] <= 1.65f, f("a cave's one-shot hard to the right: %.2f times the left", lr[1] / lr[0]));
		StringBuilder line = new StringBuilder();
		boolean ok = true;
		for (Cave cave : new Cave[]{Cave.LUSH, Cave.DRIP, Cave.CRYSTAL, Cave.MUSHROOM, Cave.COPPER, Cave.ICE, Cave.RIVER, Cave.DARK, Cave.PLAIN}) {
			Synth synth = new Synth();
			synth.dry(true);
			float[] out = play(synth, new MixSim(RATE, true), scene(s -> {
				s.master = 1.0f;
				s.temp = 0.5f;
				s.enclosed = 1.0f;
				s.drips = 1.0f;
				s.right = new float[]{1.0f, 0.0f};
				s.cave = cave;
			}), 32.0f);
			int from = 48_000 * 2 * 2;
			List<float[]> slices = new ArrayList<>();
			for (int i = from; i + 1920 * 2 <= out.length; i += 1920 * 2) {
				double l = 0.0, r = 0.0;
				for (int k = i; k < i + 1920 * 2; k += 2) {
					l += (double) out[k] * out[k];
					r += (double) out[k + 1] * out[k + 1];
				}
				slices.add(new float[]{(float) l, (float) r});
			}
			float loudest = 0.0f;
			for (float[] s : slices) {
				loudest = Math.max(loudest, Math.max(s[0], s[1]));
			}
			float worst = 0.0f;
			for (float[] s : slices) {
				if (Math.max(s[0], s[1]) > 0.05f * loudest) {
					worst = Math.max(worst, (float) Math.sqrt(Math.max(s[0], s[1]) / Math.max(Math.min(s[0], s[1]), 1e-12f)));
				}
			}
			ok &= worst <= 1.7f;
			line.append(f(" %s %.2f", cave, worst));
		}
		say("  the most one ear has over the other, drips alone, dry:" + line);
		check(ok, "a cave's drips are never more than 1.7 times as loud in one ear");
	}

	private static WaterBeds underRock(float blocks, float d, float under) {
		Env e = new Env();
		e.water = Math.min(blocks * Env.heard(d) / 45.0f, 1.0f);
		e.flowing = 1.0f;
		e.running = Math.min(blocks * Env.heard(d) / Env.RUNNING, 1.0f);
		e.under = under;
		e.enclosed = under;
		return Synth.waterBeds(Soundscape.scene(e, 1.0f, 0.0f));
	}

	/**
	 * James: "the underground river has no rush". Under the rock, the running water the blocks show plays the mid river's
	 * rush, more the more of it and the nearer, and a roar under it where much runs close; as loud as an open mid river at
	 * its bank for a big one at hand. Out in the open the same water is the brook's, no rush.
	 */
	private static void aRiverUnderTheRockRushesByHowMuchAndHowNear() {
		float[] last = {0.0f, 0.0f};
		boolean more = true;
		for (float blocks : new float[]{10, 30, 80, 200, 400}) {
			WaterBeds w = underRock(blocks, 6.0f, 1.0f);
			more &= w.rush.gain > last[0] || w.roar.gain > last[1];
			last = new float[]{w.rush.gain, w.roar.gain};
		}
		check(more, "under the rock, more water, more rush");
		last = new float[]{Float.MAX_VALUE, Float.MAX_VALUE};
		boolean less = true;
		for (float d : new float[]{3, 8, 16, 30}) {
			WaterBeds w = underRock(200.0f, d, 1.0f);
			less &= w.rush.gain < last[0] || w.roar.gain < last[1];
			last = new float[]{w.rush.gain, w.roar.gain};
		}
		check(less, "under the rock, further, less rush");
		float openBank = Synth.waterBeds(scene(s -> s.rush = 1.0f)).rush.gain;
		WaterBeds big = underRock(200.0f, 4.0f, 1.0f);
		check(big.rush.gain > 0.75f * openBank && big.roar.gain > 0.1f, "a big river at hand under the rock: a mid river's bank " + big);
		check(underRock(30.0f, 25.0f, 1.0f).rush.gain < 0.5f * big.rush.gain, "a little water far off: a little rush");
		check(underRock(200.0f, 4.0f, 0.0f).rush.gain == 0.0f, "in the open, the brook's");
		// Ranges' deep river, as the caves' senses will tell of it (its points 4 blocks apart along its course)
		Function<float[], float[]> deep = a -> {
			float width = a[0], off = a[2];
			int points = (int) a[1];
			List<Rivers.Water> waters = new ArrayList<>();
			for (int k = 0; k < points; k++) {
				float along = (k - points / 2.0f) * 4.0f;
				waters.add(new Rivers.Water(width, 1.0f, new float[]{1.0f, 0.0f}, (float) Math.sqrt(off * off + along * along), 4.0f));
			}
			float blocks = Rivers.runningHeard(waters).blocks();
			Env e = new Env();
			e.water = Math.min(blocks / 45.0f, 1.0f);
			e.flowing = 1.0f;
			e.running = Math.min(blocks / Env.RUNNING, 1.0f);
			e.under = 1.0f;
			e.enclosed = 1.0f;
			WaterBeds w = Synth.waterBeds(Soundscape.scene(e, 1.0f, 0.0f));
			return new float[]{w.rush.gain, w.roar.gain};
		};
		float prev = 0.0f;
		boolean grows = true;
		for (int points : new int[]{2, 6, 12, 24}) {
			float[] w = deep.apply(new float[]{5.0f, points, 4.0f});
			grows &= w[0] + w[1] > prev;
			prev = w[0] + w[1];
		}
		check(grows, "a deep river: more of it, more rush");
		prev = Float.MAX_VALUE;
		boolean fades = true;
		for (float off : new float[]{3, 10, 20, 40}) {
			float[] w = deep.apply(new float[]{5.0f, 24, off});
			fades &= w[0] + w[1] < prev;
			prev = w[0] + w[1];
		}
		check(fades, "a deep river: further, less");
		check(deep.apply(new float[]{5.0f, 24, 3.0f})[0] > 0.75f * openBank, "beside a deep river: a mid river's bank");
	}

	private static Scene still() {
		return scene(s -> {
			s.master = 1.0f;
			s.temp = 0.5f;
			s.right = new float[]{1.0f, 0.0f};
		});
	}

	private static float[] energy6(Scene s) {
		return energy(play(s, 6.0f), 48_000 * 2 * 2);
	}

	/**
	 * A copper cave's steam vents hiss from where they are, never in one ear alone, and as much as they are heard
	 * ({@code Env.ventHeard}: none where there are none).
	 */
	private static void aCopperCavesVentsHissFromWhereTheyAre() {
		Scene still = still();
		float[] c = energy6(with(still, s -> {
			s.enclosed = 1.0f;
			s.cave = Cave.COPPER;
		}));
		float last = Float.MAX_VALUE;
		boolean ok = true;
		StringBuilder line = new StringBuilder();
		for (float d : new float[]{2, 9, 27}) {
			float[] e = energy6(with(still, s -> {
				s.ventHiss = Env.ventHeard(d);
				s.ventPan = 1.0f;
			}));
			float l = e[0], r = e[1];
			float dbv = 10.0f * (float) Math.log10((l + r) / (c[0] + c[1]));
			line.append(f(" %.0f off %+.1f dB (right/left %.2f);", d, dbv, Math.sqrt(r / l)));
			ok &= l + r < last;
			ok &= d < 3.0f ? dbv > -2.0f : d > 20.0f ? dbv < -12.0f : true;
			ok &= r > l && Math.sqrt(r / l) < 1.8;
			last = l + r;
		}
		say("  a vent to the right, on the copper cave's own sound:" + line);
		check(ok, "a vent hisses nearer louder, from its side, never in one ear");
		float[] none = energy6(still);
		check(none[0] + none[1] < 1e-3f * (c[0] + c[1]), "no vent, no hiss");
	}

	/**
	 * A vent bursting hisses louder (by the copper cave's own sound: within its quieter mix); slag bubbles low from where
	 * it is, under the cave's air and under a vent at hand.
	 */
	private static void aVentBurstsLouderAndSlagBubblesLow() {
		Scene still = still();
		float[] c = energy6(with(still, s -> {
			s.enclosed = 1.0f;
			s.cave = Cave.COPPER;
		}));
		Function<float[], Float> dbOf = e -> 10.0f * (float) Math.log10((e[0] + e[1]) / (c[0] + c[1]));
		java.util.function.BiFunction<Float, Float, Float> at = (d, burst) -> dbOf.apply(energy6(with(still, s -> {
			s.ventHiss = Env.ventHeard(d);
			s.ventPan = 1.0f;
			s.ventBurst = burst;
		})));
		float calm = at.apply(4.0f, 0.0f), burst = at.apply(4.0f, 1.0f);
		float calm8 = at.apply(8.0f, 0.0f), burst8 = at.apply(8.0f, 1.0f);
		float far = at.apply(24.0f, 1.0f);
		float[] lo = energy6(with(still, s -> {
			s.slag = 0.8f;
			s.slagPan = -1.0f;
		}));
		float slag = dbOf.apply(lo);
		say(f("  a vent: 4 off %+.1f dB, bursting %+.1f; 8 off %+.1f, bursting %+.1f; 24 off bursting %+.1f; slag at hand %+.1f, left/right %.2f",
				calm, burst, calm8, burst8, far, slag, Math.sqrt(lo[0] / lo[1])));
		check(burst - calm > 7.0f && burst8 - calm8 > 7.0f, "a burst clearly heard within 8 blocks");
		check(burst8 > 2.0f && burst < 12.0f, "over the cave's sound at 8 blocks, never a blast at hand");
		check(far < -8.0f, "far off, faint");
		check(slag < calm && slag > -12.0f, "slag heard, under a vent at hand");
		check(lo[0] > lo[1], "slag from the left");
	}

	private static void aForestIsHeardAndNeverClips() {
		float[] out = play(forest(), 12.0f);
		float level = rms(out, 48_000 * 2);
		check(level > 0.003f && level < 0.2f && finite(out) && peak(out) < 1.0f, f("a forest is heard (rms %.4f) and never clips (peak %.3f)", level, peak(out)));
	}

	/**
	 * everything_at_once_still_fits, as the game plays it: everything at once at the settings' most (100%, a master of
	 * 0.4), the engine holding each voice to 1, and its mix (linear: no soft edge) still under full scale. And at the
	 * settings' default no voice is asked for more than 1.
	 */
	private static void everythingAtOnceStillFits() {
		Consumer<Scene> all = s -> {
			s.wind = 1.0f; s.gust = 1.0f; s.leaves = 1.0f; s.howl = 1.0f; s.enclosed = 0.5f; s.brook = 1.0f; s.falls = 1.0f; s.shore = 1.0f;
			s.birds = 1.6f; s.crickets = 1.0f; s.cicadas = 1.0f; s.frogs = 1.0f; s.owls = 1.0f; s.drips = 1.0f; s.temp = 1.0f;
		};
		MixSim most = new MixSim(RATE, false);
		float[] out = play(new Synth(), most, with(quiet(), s -> {
			all.accept(s);
			s.master = Soundscape.SOUND_SCALE;
		}), 10.0f);
		say(f("  everything at once at 100%%: peak %.3f, rms %.4f; the loudest voice asked for %.2f", peak(out), rms(out, 48_000 * 4), most.mostAsked));
		check(finite(out) && peak(out) < 1.0f, "everything at once at the settings' most still fits under full scale");
		MixSim def = new MixSim(RATE, false);
		play(new Synth(), def, with(loudest(), s -> s.master = Soundscape.DEFAULT_SOUND * Soundscape.SOUND_SCALE), 10.0f);
		check(def.mostAsked <= 1.0f, f("at the default setting, every layer at full, no voice asks for more than the engine gives (%.2f)", def.mostAsked));
	}

	/** Every layer at full, the master at 1. */
	static Scene loudest() {
		return scene(s -> {
			s.master = 1.0f; s.wind = 1.0f; s.gust = 1.0f; s.leaves = 1.0f; s.howl = 1.0f; s.brook = 1.0f; s.falls = 1.0f; s.fallsBig = 1.0f;
			s.fallsClose = 1.0f; s.shore = 1.0f; s.babble = 1.0f; s.rush = 1.0f; s.river = 1.0f; s.surf = 1.0f; s.stormSurf = 1.0f;
			s.patterLeaves = 1.0f; s.patterRock = 1.0f; s.blizzard = 1.0f; s.geyser = 1.0f; s.springs = 1.0f; s.creak = 1.0f;
			s.birds = 1.6f; s.crickets = 1.0f; s.cicadas = 1.0f; s.frogs = 1.0f; s.owls = 1.0f; s.temp = 0.6f; s.right = new float[]{1.0f, 0.0f};
		});
	}

	private static float level(Scene s, float seconds, int fromSeconds) {
		return rms(play(s, seconds), 48_000 * 2 * fromSeconds);
	}

	/**
	 * A strong wind is held 4-6 dB under where it was (James, 2026-12-03: loud at 15 m/s), a light breeze as it was;
	 * flying fast likewise. {@code was}: the Rust's levels measured before.
	 */
	private static void aStrongWindIsHeldDownAndABreezeLeftAlone() {
		Scene quiet = quiet();
		float at15 = db(Synth.strong(Env.skyWind(new float[]{1.0f, 0.0f}, 15.0f, 0.0f, 0.0f)[2]), 1.0f);
		float at6 = db(Synth.strong(Env.skyWind(new float[]{1.0f, 0.0f}, 6.0f, 0.0f, 0.0f)[2]), 1.0f);
		check(at15 >= -6.0f && at15 <= -4.0f && at6 > -0.2f && Synth.strong(0.2f) == 1.0f && Synth.strong(0.35f) == 1.0f,
				f("the curve: 15 m/s %+.1f dB, 6 m/s %+.1f dB", at15, at6));
		Object[][] cases = {
				{"wind (full)", (Consumer<Scene>) s -> { s.wind = 1.0f; s.gust = 1.0f; }, 0.1182f, -6.5f, -4.0f},
				{"wind on a ridge (full)", (Consumer<Scene>) s -> { s.wind = 1.0f; s.gust = 1.0f; s.howl = 1.0f; }, 0.1449f, -6.5f, -4.0f},
				// (a breeze (0.6, gusting 0.6: about 11 m/s) a little down)
				{"wind (0.6, gusting 0.6)", (Consumer<Scene>) s -> { s.wind = 0.6f; s.gust = 0.6f; }, 0.0460f, -3.0f, -1.0f},
		};
		for (Object[] c : cases) {
			@SuppressWarnings("unchecked")
			Consumer<Scene> fx = (Consumer<Scene>) c[1];
			float d = db(level(with(quiet, fx), 24.0f, 4), (float) c[2]);
			check(d >= (float) c[3] && d <= (float) c[4], f("strong wind: %s %+.1f dB from before (the Rust's %.1f..%.1f)", c[0], d, c[3], c[4]));
		}
		float full = db(Synth.strong(1.0f), 1.0f);
		check(full >= -6.0f && full <= -4.0f, "flying at full speed held down too");
	}

	/**
	 * A storm on the beach sits a little above a windy beach, 1.5 to 5 dB, never harsh: the storm's sea alone under a
	 * waterfall up close. The gale is held down, so it is the storm's sea that lifts the storm beach.
	 */
	private static void aStormOnTheBeachSitsALittleAboveAWindyOne() {
		Scene quiet = with(quiet(), s -> s.birdsong = Birdsong.COAST);
		Scene windy = with(quiet, s -> {
			s.shore = 1.0f;
			s.waterPan = 0.0f;
			s.wind = 0.6f;
			s.gust = 0.6f;
			s.birds = 0.6f;
		});
		Scene storm = with(windy, s -> {
			s.wind = 0.95f;
			s.gust = 0.8f;
			s.birds = 0.1f;
			s.patterRock = 0.45f;
			s.stormSurf = 1.0f;
		});
		float w = level(windy, 30.0f, 4), st = level(storm, 30.0f, 4), bare = level(with(storm, s -> s.stormSurf = 0.0f), 30.0f, 4);
		float sea = level(with(quiet, s -> s.stormSurf = 1.0f), 30.0f, 4);
		float falls = level(with(quiet, s -> s.falls = 1.0f), 30.0f, 4);
		say(f("  a windy beach %.4f; a storm on it %.4f (%+.1f dB), without the storm's sea %+.1f dB; the storm's sea alone %+.1f dB from the falls up close",
				w, st, db(st, w), db(bare, w), db(sea, falls)));
		check(db(st, w) >= 1.5f && db(st, w) <= 5.0f, "a storm on the beach a little above a windy one");
		check(db(st, bare) > 0.75f, "the storm's sea lifts the storm beach");
		check(db(sea, falls) < -1.5f, "the sea in a storm under the falls up close");
	}

	/**
	 * Every layer sits among the others: the pack's layers at full are each heard and none is louder than twice a
	 * waterfall up close; the recorded layers that replaced generated ones are within 4 dB of the level the generated one
	 * had ({@code was}). Where each lands is printed.
	 */
	private static void thePackLayersAreBalancedWithTheRest() {
		Scene quiet = quiet();
		float falls = level(with(quiet, s -> s.falls = 1.0f), 24.0f, 4);
		Object[][] layers = {
				{"falls far off (0.3)", (Consumer<Scene>) s -> s.falls = 0.3f, 0.0182f},
				{"a big river roaring", (Consumer<Scene>) s -> s.river = 1.0f, 0.0f},
				{"a stream babbling", (Consumer<Scene>) s -> s.babble = 1.0f, 0.0f},
				{"a river rushing", (Consumer<Scene>) s -> s.rush = 1.0f, 0.0f},
				{"a big waterfall", (Consumer<Scene>) s -> { s.falls = 1.0f; s.fallsBig = 1.0f; }, 0.0f},
				{"surf", (Consumer<Scene>) s -> s.surf = 1.0f, 0.0f},
				{"the sea in a storm", (Consumer<Scene>) s -> s.stormSurf = 1.0f, 0.0f},
				{"springs", (Consumer<Scene>) s -> s.springs = 1.0f, 0.0f},
				{"geyser", (Consumer<Scene>) s -> s.geyser = 1.0f, 0.0f},
				{"ice", (Consumer<Scene>) s -> s.creak = 1.0f, 0.0f},
				{"rain on leaves", (Consumer<Scene>) s -> s.patterLeaves = 1.0f, 0.0f},
				{"rain on rock", (Consumer<Scene>) s -> s.patterRock = 1.0f, 0.0f},
				{"blizzard", (Consumer<Scene>) s -> s.blizzard = 1.0f, 0.0f},
				{"brook", (Consumer<Scene>) s -> s.brook = 1.0f, 0.0498f},
				{"shore", (Consumer<Scene>) s -> s.shore = 1.0f, 0.0750f},
				{"cicadas (bursts)", (Consumer<Scene>) s -> s.cicadas = 1.0f, 0.0f},
				{"owls", (Consumer<Scene>) s -> s.owls = 1.0f, 0.0174f, 180.0f},
				{"drips (in the open)", (Consumer<Scene>) s -> s.drips = 1.0f, 0.0040f, 180.0f},
				{"a cave", (Consumer<Scene>) s -> s.enclosed = 1.0f, 0.0462f},
				{"wind in leaves (0.6, 0.8)", (Consumer<Scene>) s -> { s.wind = 0.6f; s.gust = 0.8f; s.leaves = 1.0f; }, 0.0553f},
				// (a gale: held STRONG_FLOOR under the generated level, 2026-12-03)
				{"wind in leaves (full)", (Consumer<Scene>) s -> { s.wind = 1.0f; s.gust = 1.0f; s.leaves = 1.0f; }, 0.1228f * Synth.Gain.STRONG_FLOOR},
				{"wind (0.6, gusting 0.6)", (Consumer<Scene>) s -> { s.wind = 0.6f; s.gust = 0.6f; }, 0.0485f},
				{"wind (full)", (Consumer<Scene>) s -> { s.wind = 1.0f; s.gust = 1.0f; }, 0.1247f * Synth.Gain.STRONG_FLOOR},
				{"wind on a ridge (full)", (Consumer<Scene>) s -> { s.wind = 1.0f; s.gust = 1.0f; s.howl = 1.0f; }, 0.1569f * Synth.Gain.STRONG_FLOOR},
				{"crickets", (Consumer<Scene>) s -> s.crickets = 1.0f, 0.0228f},
				{"frogs", (Consumer<Scene>) s -> s.frogs = 1.0f, 0.0123f},
				{"birds, woodland", (Consumer<Scene>) s -> s.birds = 1.0f, 0.0158f},
				{"birds, open (larks)", (Consumer<Scene>) s -> { s.birds = 1.0f; s.birdsong = Birdsong.OPEN; }, 0.0f},
				{"the desert, a breeze", (Consumer<Scene>) s -> { s.wind = 0.4f; s.gust = 0.4f; s.birds = 0.35f; s.birdsong = Birdsong.DESERT; }, 0.0f},
				{"the savanna, a breeze", (Consumer<Scene>) s -> { s.wind = 0.4f; s.gust = 0.4f; s.birds = 0.7f; s.cicadas = 0.6f; s.birdsong = Birdsong.SAVANNA; }, 0.0f},
				{"the savanna at dusk", (Consumer<Scene>) s -> { s.wind = 0.3f; s.gust = 0.3f; s.birds = 0.9f; s.dusk = 1.0f; s.crickets = 0.4f; s.birdsong = Birdsong.SAVANNA; }, 0.0f},
				{"birds, northern", (Consumer<Scene>) s -> { s.birds = 1.0f; s.birdsong = Birdsong.NORTHERN; }, 0.0109f, 180.0f},
				{"birds, jungle", (Consumer<Scene>) s -> { s.birds = 1.0f; s.birdsong = Birdsong.JUNGLE; }, 0.0208f},
				{"birds, coast", (Consumer<Scene>) s -> { s.birds = 1.0f; s.birdsong = Birdsong.COAST; }, 0.0209f},
		};
		say(f("  loudness (rms, full) %-26s %.4f (%5.1f dBFS)  %+.1f dB from the generated 0.0667", "falls", falls, 20 * Math.log10(falls), db(falls, 0.0667f)));
		List<String> off = new ArrayList<>();
		if (Math.abs(db(falls, 0.0667f)) >= 4.0f) {
			off.add("falls");
		}
		Map<String, Float> got = new HashMap<>();
		for (Object[] l : layers) {
			@SuppressWarnings("unchecked")
			Consumer<Scene> c = (Consumer<Scene>) l[1];
			float lv = level(with(quiet, c), l.length > 3 ? (float) l[3] : 24.0f, 4);
			float was = (float) l[2];
			got.put((String) l[0], lv);
			String against = was > 0.0f ? f("  %+.1f dB from the generated %.4f", db(lv, was), was) : "";
			say(f("  loudness (rms, full) %-26s %.4f (%5.1f dBFS)%s", l[0], lv, 20 * Math.log10(lv), against));
			boolean fits = was > 0.0f ? Math.abs(db(lv, was)) < 4.0f : lv > 0.05f * falls && lv < 2.0f * falls;
			if (!fits) {
				off.add((String) l[0]);
			}
		}
		check(off.isEmpty(), "every layer in balance with the rest " + off);
		// (the leaves' own share over the wind they're in, as the generated hiss had it: 0.0154)
		float wind = level(with(quiet, s -> {
			s.wind = 0.6f;
			s.gust = 0.8f;
		}), 24.0f, 4);
		float inLeaves = got.get("wind in leaves (0.6, 0.8)");
		float leaves = (float) Math.sqrt(Math.max(inLeaves * inLeaves - wind * wind, 0.0f));
		check(Math.abs(db(leaves, 0.0154f)) < 4.0f, f("the leaves' own share in the wind %.4f, %+.1f dB from the generated 0.0154", leaves, db(leaves, 0.0154f)));
	}

	/** No bed with voices in it (birds, insects, frogs, a place's air) loops in under 45 s: a shorter one is heard to repeat. */
	private static void noBedWithVoicesRepeatsWithin45Seconds() {
		// (the taiga's quiet, 39.5 s, is a room tone with next to nothing in it: its recording goes no longer)
		List<String> voices = List.of("crickets", "jungle_night", "frogs_marsh", "desert_still", "jungle_day", "steppe_quiet",
				"sand_hiss", "songbirds", "dawn_chorus", "savanna_grass", "savanna_day", "savanna_dusk");
		Bank bank = Bank.get();
		List<String> shortBeds = new ArrayList<>();
		for (String name : Synth.BEDS) {
			Bank.Clip c = bank.clips[bank.find(name)];
			if (voices.contains(name) && c.seconds < 45.0) {
				shortBeds.add(name);
			}
		}
		boolean oldGone = true;
		for (BankFiles.File file : BankFiles.FILES) {
			oldGone &= !file.name().equals("cicadas") && !file.name().equals("birds_ambient");
		}
		check(shortBeds.isEmpty() && oldGone, "no bed with voices loops in under 45 s, and no old short loop ships " + shortBeds);
	}

	private static float[] envelope(Scene s, float seconds) {
		float[] out = play(s, seconds);
		int from = 48_000 * 2 * 2;
		int n = (out.length - from) / (48_000 * 2);
		float[] e = new float[n];
		for (int i = 0; i < n; i++) {
			e[i] = rms(out, from + i * 96_000, from + (i + 1) * 96_000);
		}
		return e;
	}

	private static float mean(float[] e) {
		double s = 0.0;
		for (float v : e) {
			s += (double) v * v;
		}
		return (float) Math.sqrt(s / e.length);
	}

	/**
	 * The savanna's insects come in bursts with gaps (never a drone), and the desert and the savanna sound apart: the
	 * desert near silence, the savanna full of birds.
	 */
	private static void insectsComeInBurstsAndTheDryCountrySoundsApart() {
		Scene quiet = with(quiet(), s -> s.temp = 0.8f);
		float seconds = 150.0f;
		float[] e = envelope(with(quiet, s -> {
			s.cicadas = 0.6f;
			s.birdsong = Birdsong.SAVANNA;
		}), seconds);
		float top = 0.0f;
		for (float v : e) {
			top = Math.max(top, v);
		}
		int gaps = 0, bursts = 0;
		for (int i = 0; i < e.length; i++) {
			if (e[i] < 0.1f * top) {
				gaps++;
			}
			if (i > 0 && e[i - 1] < 0.3f * top && e[i] >= 0.3f * top) {
				bursts++;
			}
		}
		float gapShare = (float) gaps / e.length;
		say(f("  cicadas: %d bursts in %.0f s, quiet %.0f%% of the time, at most %.4f rms", bursts, seconds, 100 * gapShare, top));
		check(gapShare > 0.3f && bursts >= 2 && bursts <= 14, "cicadas come in bursts with gaps");
		Scene desert = with(quiet, s -> { s.wind = 0.35f; s.gust = 0.4f; s.birds = 0.35f; s.birdsong = Birdsong.DESERT; });
		Scene savanna = with(quiet, s -> { s.wind = 0.35f; s.gust = 0.4f; s.birds = 0.7f; s.cicadas = 0.6f; s.birdsong = Birdsong.SAVANNA; });
		float d = mean(envelope(desert, seconds)), sv = mean(envelope(savanna, seconds));
		float wind = mean(envelope(with(quiet, s -> { s.wind = 0.35f; s.gust = 0.4f; s.birdsong = Birdsong.WOODLAND; }), seconds));
		float ownD = (float) Math.sqrt(Math.max(d * d - wind * wind, 0.0f)), ownS = (float) Math.sqrt(Math.max(sv * sv - wind * wind, 0.0f));
		say(f("  a day in the desert %.4f, on the savanna %.4f; over the wind (%.4f) the desert's own %.4f, the savanna's own %.4f", d, sv, wind, ownD, ownS));
		check(ownD < 0.6f * ownS, "the desert much quieter than the savanna");
		check(ownD > 0.002f, "the desert not silent under its wind");
		// a night in the desert: a cricket now and then, not a chorus
		Function<Birdsong, Float> crickets = bs -> {
			Function<Float, Scene> night = c -> with(quiet, s -> { s.wind = 0.2f; s.gust = 0.3f; s.crickets = c; s.birdsong = bs; });
			float a = mean(envelope(night.apply(0.25f), seconds)), b = mean(envelope(night.apply(0.0f), seconds));
			return (float) Math.sqrt(Math.max(a * a - b * b, 0.0f));
		};
		float dry = crickets.apply(Birdsong.DESERT), chorus = crickets.apply(Birdsong.OPEN);
		say(f("  crickets at night: the desert's %.4f, open country's chorus %.4f", dry, chorus));
		check(dry < 0.7f * chorus, "the desert's night not as full of crickets as the plains'");
	}

	/** The geyser's burst plays once as its column goes up, not while it plays on or rests. */
	private static void aGeyserBurstsOnceAsItErupts() {
		Synth synth = new Synth();
		MixSim sim = new MixSim(RATE, true);
		Scene quiet = quiet();
		play(synth, sim, quiet, 3.0f);
		boolean rest = synth.bursts() == 0;
		// (as ranges' geyser gives it: a climb over a second and a half, held while the block erupts)
		for (int step = 0; step < 30; step++) {
			float s = Math.min(step / 30.0f, 1.0f);
			play(synth, sim, with(quiet, x -> x.geyser = 0.4f * s * s * (3.0f - 2.0f * s)), TICK);
		}
		play(synth, sim, with(quiet, x -> x.geyser = 0.4f), 4.0f);
		boolean once = synth.bursts() == 1;
		play(synth, sim, with(quiet, x -> x.geyser = 0.1f), 4.0f);
		play(synth, sim, with(quiet, x -> x.geyser = 0.0f), 4.0f);
		check(rest && once && synth.bursts() == 1, "a geyser bursts once as it goes up, not at rest or as it falls back (" + synth.bursts() + ")");
	}

	/**
	 * The default loudness is the old scale's 20% (the level players found right; the old default, 70%, was too loud):
	 * 3.5 times quieter than the old default.
	 */
	private static void theDefaultPlaysAsTheOldTwentyPercent() {
		float def = Soundscape.DEFAULT_SOUND * Soundscape.SOUND_SCALE;
		check(Math.abs(def - 0.2f) < 1e-6f, "the default plays at the old 20%");
		Scene quiet = scene(s -> {
			s.temp = 0.6f;
			s.right = new float[]{1.0f, 0.0f};
		});
		Object[][] places = {
				{"a woodland in a breeze", (Consumer<Scene>) s -> { s.wind = 0.6f; s.gust = 0.8f; s.leaves = 1.0f; s.birds = 1.0f; }},
				{"by a waterfall", (Consumer<Scene>) s -> s.falls = 1.0f},
				{"a gale on a ridge", (Consumer<Scene>) s -> { s.wind = 1.0f; s.gust = 1.0f; s.howl = 1.0f; }},
		};
		boolean ok = true;
		StringBuilder line = new StringBuilder();
		for (Object[] p : places) {
			@SuppressWarnings("unchecked")
			Consumer<Scene> c = (Consumer<Scene>) p[1];
			float now = level(with(with(quiet, c), s -> s.master = def), 16.0f, 4);
			float was = level(with(with(quiet, c), s -> s.master = 0.7f), 16.0f, 4);
			line.append(f(" %s %.4f (%.1f dBFS, %+.1f dB);", p[0], now, 20 * Math.log10(now), db(now, was)));
			ok &= now < was * 0.4f && now > 0.002f;
		}
		say("  at the default:" + line);
		check(ok, "at the default, each place well under the old default and still heard");
	}

	/**
	 * Flying: the air's rush grows with the speed (a gale's loudness at full speed, not past it), and the place below
	 * fades with the height: low down still heard (dulled), far above gone.
	 */
	private static void flyingRushesWithTheSpeedAndLeavesTheLandBelow() {
		Scene quiet = scene(s -> {
			s.master = 0.2f;
			s.temp = 0.6f;
			s.right = new float[]{1.0f, 0.0f};
		});
		Scene woods = with(quiet, s -> { s.wind = 0.3f; s.gust = 0.5f; s.leaves = 1.0f; s.birds = 1.0f; });
		float gale = level(with(quiet, s -> { s.wind = 1.0f; s.gust = 1.0f; s.howl = 1.0f; }), 12.0f, 4);
		float slow = level(with(quiet, s -> { s.flight = 1.0f; s.airspeed = 0.1f; }), 12.0f, 4);
		float fast = level(with(quiet, s -> { s.flight = 1.0f; s.airspeed = 1.0f; }), 12.0f, 4);
		say(f("  flying: slow %+.1f dB, fast %+.1f dB against a gale on a ridge", db(slow, gale), db(fast, gale)));
		check(fast > 2.0f * slow, "the rush grows with the speed");
		check(db(fast, gale) > -6.0f && db(fast, gale) < 3.0f, "full speed about a gale");
		float ground = level(woods, 12.0f, 4);
		Function<Float, Float> below = aloft -> {
			float w = level(with(woods, s -> { s.flight = 1.0f; s.aloft = aloft; }), 12.0f, 4);
			float air = level(with(quiet, s -> { s.flight = 1.0f; s.aloft = aloft; s.wind = woods.wind; s.gust = woods.gust; }), 12.0f, 4);
			return (float) Math.sqrt(Math.max(w * w - air * air, 0.0f));
		};
		float low = below.apply(0.1f), high = below.apply(1.0f);
		say(f("  the woods below: low %+.1f dB, far above %+.1f dB", db(low, ground), db(high, ground)));
		check(low > 0.3f * ground && low < ground, "low down the woods still heard, dulled");
		check(high < 0.35f * ground, "far above the woods all but gone");
	}

	/** A sound from the right is louder on the right, and turning round puts it on the left. */
	private static void aSourceKeepsItsPlaceAsTheHeadTurns() {
		Scene quiet = quiet();
		float[] right = energy(play(with(quiet, s -> { s.geyser = 0.8f; s.geyserPan = 1.0f; }), 8.0f), 48_000 * 4);
		float[] left = energy(play(with(quiet, s -> { s.geyser = 0.8f; s.geyserPan = -1.0f; }), 8.0f), 48_000 * 4);
		check(right[1] > 3.0f * right[0] && left[0] > 3.0f * left[1], "a geyser on the right is heard on the right, on the left on the left");
	}

	static Env previewEnv(Soundscape.Preview p) {
		Env e = new Env();
		e.habitat = Habitat.habitat(p.biome());
		p.tune().accept(e);
		return e;
	}

	private static boolean none(Wet w) {
		return w.gain < 1e-4f;
	}

	/**
	 * James's five places, through the map's streams, the env and the scene to the water's beds: a stream 2 wide babbles
	 * and nothing else; a river 6 wide rushes; one 20 wide roars with the rush under it; a still pond laps and plays no
	 * stream; a big waterfall plays the big falls' bed. No river's bed is the block scan's brook or the shore's lapping.
	 */
	private static void eachRiverPlaysInTheBedsOfItsSize() {
		Map<String, Scene> scenes = new HashMap<>();
		Map<String, WaterBeds> beds = new HashMap<>();
		for (Soundscape.Preview p : Soundscape.previews()) {
			if (p.name().startsWith("river-")) {
				Scene s = Soundscape.scene(previewEnv(p), 1.0f, 0.0f);
				scenes.put(p.name(), s);
				beds.put(p.name(), Synth.waterBeds(s));
			}
		}
		WaterBeds b = beds.get("river-stream-2");
		Scene sc = scenes.get("river-stream-2");
		check(b.babble.gain > 0.2f && none(b.rush) && none(b.roar) && sc.babbleFar < 0.35f && sc.streamSlow < 0.5f, "a stream 2 wide babbles, from its bank, running");
		b = beds.get("river-6");
		sc = scenes.get("river-6");
		check(b.rush.gain > 0.3f && none(b.babble) && b.roar.gain > 0.03f && sc.river < 0.5f * sc.rush, "a river 6 wide rushes, the roar coming in");
		b = beds.get("river-20");
		sc = scenes.get("river-20");
		float under = 20.0f * (float) Math.log10(sc.rush / sc.river);
		check(b.roar.gain > 0.5f && none(b.babble) && under >= -8.0f && under <= -4.0f, f("a river 20 wide roars, the rush %+.1f dB under it", under));
		Scene mouth = scenes.get("river-mouth-13");
		b = beds.get("river-mouth-13");
		check(b.roar.gain > 0.2f && mouth.river > 1.3f * mouth.rush && none(b.babble), "Ranges' widest round the mouth mostly roars");
		Scene gorge = scenes.get("river-fast-gorge");
		b = beds.get("river-fast-gorge");
		check(b.roar.gain > 0.5f && gorge.river > 1.6f * gorge.rush && none(b.babble), "its fastest mid river roars");
		check(gorge.streamSlow < 0.05f && mouth.streamSlow > 0.4f && b.roar.air > beds.get("river-mouth-13").roar.air, "the gorge's water brighter than the mouth's");
		sc = scenes.get("river-pond");
		b = beds.get("river-pond");
		check(sc.babble + sc.rush + sc.river == 0.0f && b.shore.gain > 0.1f, "a pond is no stream, and laps");
		b = beds.get("river-falls-big");
		check(b.fallsBig.gain > 0.3f && b.fallsNear.gain < 1e-3f && b.fallsFar.gain < 1e-3f, "a big fall plays the big falls' bed");
		boolean clean = true;
		for (String name : new String[]{"river-stream-2", "river-6", "river-20", "river-falls-big", "river-mouth-13", "river-fast-gorge"}) {
			clean &= none(beds.get(name).brook) && none(beds.get(name).shore);
		}
		check(clean, "no river's bed is the brook's or the shore's");
		Function<float[], Float> air = a -> Synth.waterBeds(scene(s -> {
			s.rush = 0.5f;
			s.rushFar = a[0];
			s.streamSlow = a[1];
		})).rush.air;
		check(air.apply(new float[]{0, 0}) > 17_000.0f && air.apply(new float[]{0, 1}) < 3_100.0f && air.apply(new float[]{0.9f, 0}) < 4_000.0f,
				"slow water and far water duller");
	}

	private static WaterBeds fallBeds(Rivers.Fall fall, boolean stream) {
		Env e = new Env();
		e.habitat = Habitat.habitat("minecraft:river");
		if (stream) {
			Rivers.Water water = new Rivers.Water(3.1f, 2.87f, new float[]{1.0f, 0.0f}, 9.0f, 8.0f);
			e.hearStreams(Rivers.streamVoices(List.of(water)), 1.0f);
		}
		e.farFalls = fall.level();
		e.fallsDir = fall.dir().clone();
		e.fallsBig = fall.size();
		e.fallsClose = fall.close();
		return Synth.waterBeds(Soundscape.scene(e, 1.0f, 0.0f));
	}

	/**
	 * The seed's tallest fall (James's rs-bigfall: 16 high, 3.1 wide, a fast stream 3.1 wide at its foot) plays the big
	 * waterfall's bed, plainly over the stream, from beside it out to 30 blocks; a cascade's step 5 high splashes in the
	 * falls' near bed close by.
	 */
	private static void aBigFallIsPlainAndACascadeSplashes() {
		boolean ok = true;
		float[][] over = {{5, 2.0f}, {15, 2.0f}, {30, 1.5f}};
		for (float[] o : over) {
			WaterBeds b = fallBeds(Rivers.fallHeard(16.0f, 3.1f, o[0], new float[]{0.6f, -0.8f}), true);
			ok &= b.fallsBig.gain > 0.7f && b.fallsBig.gain > o[1] * b.babble.gain && b.fallsNear.gain < 1e-3f && b.fallsFar.gain < 1e-3f;
		}
		check(ok, "the big fall's bed plain over its stream out to 30 blocks");
		check(fallBeds(Rivers.fallHeard(16.0f, 3.1f, 60.0f, new float[]{0.6f, -0.8f}), true).fallsBig.gain > 0.3f, "heard at 60 blocks");
		WaterBeds near = fallBeds(Rivers.fallHeard(5.0f, 2.0f, 3.0f, new float[]{1.0f, 0.0f}), false);
		check(near.fallsNear.gain > 0.3f && near.fallsNear.gain > 3.0f * near.fallsFar.gain && near.fallsBig.gain < 1e-3f, "a cascade's step splashes at hand");
		WaterBeds far = fallBeds(Rivers.fallHeard(5.0f, 2.0f, 30.0f, new float[]{1.0f, 0.0f}), false);
		check(far.fallsNear.gain + far.fallsFar.gain < 0.2f, "and is faint at 30 blocks");
		// (and from where the fall is: west is the right hand facing south)
		check(fallBeds(Rivers.fallHeard(16.0f, 3.1f, 15.0f, new float[]{-1.0f, 0.0f}), false).fallsBig.pan > 0.99f, "a fall to the west on the right, facing south");
	}

	/** Without Ranges, the blocks show the rivers: the same beds by the same widths, a river of standing source blocks as much as a running one; a pond nothing. */
	private static void theBlocksAloneGiveEachRiverItsBeds() {
		Function<Rivers.Columns, WaterBeds> beds = cols -> {
			Env e = new Env();
			e.habitat = Habitat.habitat("minecraft:river");
			e.hearStreams(Rivers.streamVoices(Rivers.blockStreams(cols, RiversCheck.EYE)), 1.0f);
			return Synth.waterBeds(Soundscape.scene(e, 1.0f, 0.0f));
		};
		Function<Wet, Boolean> on = w -> w.gain > 0.05f;
		Object[][] cases = {
				{"a stream 2 wide, running", RiversCheck.river(2, 4, Rivers.RUNNING), new boolean[]{true, false, false}},
				{"a river 6 wide, standing", RiversCheck.river(6, 4, Rivers.STILL), new boolean[]{false, true, true}},
				{"a river 20 wide, standing", RiversCheck.river(20, 4, Rivers.STILL), new boolean[]{false, true, true}},
		};
		for (Object[] c : cases) {
			WaterBeds b = beds.apply((Rivers.Columns) c[1]);
			boolean[] want = (boolean[]) c[2];
			boolean[] got = {on.apply(b.babble), on.apply(b.rush), on.apply(b.roar)};
			check(Arrays.equals(got, want), f("the blocks: %s babbles %.3f, rushes %.3f, roars %.3f", c[0], b.babble.gain, b.rush.gain, b.roar.gain));
		}
		WaterBeds pond = beds.apply(RiversCheck.land(80, (x, z) -> (x - 6) * (x - 6) + z * z <= 12 ? Rivers.STILL : Rivers.DRY));
		check(!on.apply(pond.babble) && !on.apply(pond.rush) && !on.apply(pond.roar), "the blocks: a pond is no stream");
	}

	private static void underWaterIsDullerThanAbove() {
		Scene above = scene(s -> {
			s.master = 1.0f;
			s.brook = 1.0f;
			s.right = new float[]{1.0f, 0.0f};
		});
		Scene below = with(above, s -> s.underwater = 1.0f);
		float[] a = play(above, 4.0f), b = play(below, 4.0f);
		check(treble(b) < 0.2f * treble(a), f("under water duller than above (treble %.2f of it)", treble(b) / treble(a)));
	}

	/** The energy in the difference of neighbouring samples (the treble), as the Rust's {@code windows(3).step_by(2)}. */
	private static float treble(float[] out) {
		double s = 0.0;
		for (int i = 96_000; i + 2 < out.length; i += 2) {
			double d = out[i + 2] - out[i];
			s += d * d;
		}
		return (float) s;
	}

	/** the_mix_keeps_up_with_the_sound_card, on Java: every layer playing, the mix's work a tick on the game's thread. */
	private static void theMixKeepsUp() {
		Scene all = with(quiet(), s -> {
			s.wind = 1.0f; s.gust = 1.0f; s.leaves = 1.0f; s.howl = 1.0f; s.enclosed = 0.5f; s.brook = 1.0f; s.falls = 1.0f; s.shore = 1.0f;
			s.birds = 1.6f; s.crickets = 1.0f; s.cicadas = 1.0f; s.frogs = 1.0f; s.owls = 1.0f; s.drips = 1.0f; s.temp = 1.0f;
			s.river = 1.0f; s.surf = 1.0f; s.springs = 1.0f; s.geyser = 1.0f; s.creak = 1.0f; s.patterLeaves = 1.0f; s.patterRock = 1.0f;
			s.blizzard = 1.0f; s.dawn = 1.0f; s.stormSurf = 1.0f;
		});
		Synth synth = new Synth();
		SimVoices voices = new SimVoices(RATE);
		synth.set(all);
		// (warmed: the JIT, then timed)
		for (int t = 0; t < 400; t++) {
			synth.play(TICK, voices);
		}
		long start = System.nanoTime();
		int ticks = 2000;
		for (int t = 0; t < ticks; t++) {
			synth.play(TICK, voices);
		}
		double each = (System.nanoTime() - start) / 1e6 / ticks;
		say(f("  every layer at once: the mix takes %.3f ms a tick on the game's thread, %d voices", each, voices.voices.size()));
		check(each < 0.5, "the mix takes under half a millisecond a tick");
	}
}
