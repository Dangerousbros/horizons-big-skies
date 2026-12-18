package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.fail;
import static horizons.wilds.headless.HeadlessCheck.say;
import static horizons.wilds.headless.SynthCheck.FRAMES;
import static horizons.wilds.headless.SynthCheck.RATE;
import static horizons.wilds.headless.SynthCheck.TICK;
import static horizons.wilds.headless.SynthCheck.f;
import static horizons.wilds.headless.SynthCheck.peak;
import static horizons.wilds.headless.SynthCheck.scene;
import static horizons.wilds.headless.SynthCheck.with;

import horizons.wilds.audio.Audio;
import horizons.wilds.audio.Bank;
import horizons.wilds.audio.BankPeaks;
import horizons.wilds.audio.Soundscape;
import horizons.wilds.audio.Synth;
import horizons.wilds.audio.Synth.Birdsong;
import horizons.wilds.audio.Synth.Scene;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import java.util.function.Consumer;
import org.lwjgl.openal.AL10;
import org.lwjgl.system.MemoryUtil;

/**
 * synth.rs's limiter on Java ({@link Synth.Limiter}): its two tests (the tuned mix left alone, an overload held under
 * LIMIT_OUT), the recordings' peaks it estimates from, a minute of everything at once, a quiet place untouched, and
 * (from {@link SoundEngineCheck}, on a real OpenAL device when there is one) the gains it hands on as the device holds
 * them. Heard through {@link MixSim}, as SynthCheck hears the mix.
 */
final class LimiterCheck {
	private LimiterCheck() {
	}

	/**
	 * The estimate against what is heard (through the stand-in engine, each voice held to 1 as the game's): in a dozen
	 * places, the loudest (every layer, a storm at sea) at the settings' most and over it, and the sparse ones at the
	 * Rust's master of 1, each second's estimate (its most) against the peak heard that second. In the open air it is at or over what is heard; in a cave the echo (the stand-in's model
	 * of the Rust's) peaks over it, where the mix is far under LIMIT_OUT.
	 */
	private static void theEstimateMeetsWhatIsHeard() {
		Object[][] places = {
				{"every layer at 100%", with(SynthCheck.loudest(), s -> s.master = Soundscape.SOUND_SCALE), false, false},
				{"every layer at master 1", SynthCheck.loudest(), false, false},
				{"the storm at sea at 100%", stormAtSea(), false, false},
				{"the storm at sea 4x over", with(stormAtSea(), s -> s.master = 4.0f * Soundscape.SOUND_SCALE), false, false},
				{"a forest", SynthCheck.forest(), false, false},
				{"a forest at dawn", with(SynthCheck.forest(), s -> s.dawn = 1.0f), false, false},
				{"a shore at hand", scene(s -> { s.master = 1.0f; s.shore = 1.0f; s.right = new float[]{1, 0}; }), false, false},
				{"rain on the leaves", scene(s -> { s.master = 1.0f; s.patterLeaves = 1.0f; s.leaves = 0.5f; s.right = new float[]{1, 0}; }), false, false},
				{"a night by a marsh", scene(s -> { s.master = 1.0f; s.owls = 1.0f; s.crickets = 1.0f; s.frogs = 1.0f; s.temp = 0.7f; s.right = new float[]{1, 0}; }), false, false},
				{"a coast with gulls", scene(s -> { s.master = 1.0f; s.birds = 1.6f; s.birdsong = Birdsong.COAST; s.shore = 1; s.surf = 1; s.right = new float[]{1, 0}; }), false, false},
				{"the savanna", scene(s -> { s.master = 1.0f; s.birds = 1.6f; s.cicadas = 1; s.crickets = 1; s.birdsong = Birdsong.SAVANNA; s.temp = 0.9f; s.right = new float[]{1, 0}; }), false, false},
				{"a dripping cave", scene(s -> { s.master = 1.0f; s.enclosed = 1.0f; s.drips = 1.0f; s.roomSize = 1; s.roomHard = 1; s.cave = Synth.Cave.DRIP; s.right = new float[]{1, 0}; }), false, true},
				{"a lush cave", scene(s -> { s.master = 1.0f; s.enclosed = 1.0f; s.drips = 1.0f; s.roomSize = 1; s.cave = Synth.Cave.LUSH; s.right = new float[]{1, 0}; }), false, true},
		};
		float openWorst = 0.0f, caveWorst = 0.0f;
		for (Object[] c : places) {
			Synth synth = new Synth();
			synth.limiter().unlimited(true);
			MixSim sim = new MixSim(RATE, (Boolean) c[2]);
			synth.set((Scene) c[1]);
			float[] out = new float[FRAMES * 2];
			float heard = 0.0f, estimated = 0.0f, worst = 0.0f, h = 0.0f, e = 0.0f;
			// (20 s, the first 3 left to the fades)
			for (int t = 0; t < 400; t++) {
				synth.play(TICK, sim);
				Arrays.fill(out, 0.0f);
				sim.render(out, 0, FRAMES);
				if (t < 60) {
					continue;
				}
				h = Math.max(h, peak(out));
				e = Math.max(e, synth.limiter().estimate());
				if (t % 20 == 19) {
					worst = Math.max(worst, h / e);
					heard = Math.max(heard, h);
					estimated = Math.max(estimated, e);
					h = 0.0f;
					e = 0.0f;
				}
			}
			if ((Boolean) c[3]) {
				caveWorst = Math.max(caveWorst, worst);
			} else {
				openWorst = Math.max(openWorst, worst);
			}
			say(f("  %s: heard %.3f at most, estimated %.3f; in its worst second heard %.2f of the estimate", c[0], heard, estimated, worst));
		}
		check(openWorst <= 1.0f, f("in the open air the estimate is at or over what is heard, every second (at worst %.2f of it)", openWorst));
		say(f("  (in a cave the echo peaks over it: up to %.2f of the estimate, far under %.1f)", caveWorst, Synth.LIMIT_OUT));
	}

	static void run() throws Exception {
		peaksAreTheRecordings();
		theEstimateMeetsWhatIsHeard();
		theLimiterLeavesTheTunedMixAlone();
		anOverloadNeverClips();
		aMinuteOfEverythingAtOnce();
		aQuietPlaceIsUntouched();
	}

	/** A run: what came out, and each tick's limiter gain, its estimates before and after, and the real peak heard. */
	record Run(float[] out, float[] limit, float[] estimate, float[] limited, float[] heard) {
		float min(float[] a) {
			float m = Float.MAX_VALUE;
			for (float v : a) {
				m = Math.min(m, v);
			}
			return m;
		}

		float max(float[] a) {
			float m = 0.0f;
			for (float v : a) {
				m = Math.max(m, v);
			}
			return m;
		}
	}

	static Run run(Synth synth, MixSim sim, Scene[] scenes, float secondsEach) {
		int each = Math.round(secondsEach / TICK);
		int ticks = each * scenes.length;
		float[] out = new float[ticks * FRAMES * 2];
		float[] limit = new float[ticks], estimate = new float[ticks], limited = new float[ticks], heard = new float[ticks];
		for (int t = 0; t < ticks; t++) {
			if (t % each == 0) {
				synth.set(scenes[t / each]);
			}
			synth.play(TICK, sim);
			sim.render(out, t * FRAMES, FRAMES);
			limit[t] = synth.limiter().limit();
			estimate[t] = synth.limiter().estimate();
			limited[t] = synth.limiter().limited();
			float p = 0.0f;
			for (int i = t * FRAMES * 2; i < (t + 1) * FRAMES * 2; i++) {
				p = Math.max(p, Math.abs(out[i]));
			}
			heard[t] = p;
		}
		return new Run(out, limit, estimate, limited, heard);
	}

	static Run run(Scene scene, float seconds, boolean unlimited, boolean unclamped) {
		Synth synth = new Synth();
		synth.limiter().unlimited(unlimited);
		return run(synth, new MixSim(RATE, unclamped), new Scene[]{scene}, seconds);
	}

	/** Every recording's peak and RMS as the game's decoder gives them, the table the limiter reads. */
	private static void peaksAreTheRecordings() throws Exception {
		Bank bank = Bank.get();
		StringBuilder table = new StringBuilder();
		boolean same = BankPeaks.PEAKS.length == bank.clips.length;
		float loudest = 0.0f, quietest = 1.0f;
		for (Bank.Clip clip : bank.clips) {
			short[] pcm = MixSim.Pcm.of(clip.name);
			int m = 0;
			double sum = 0.0;
			for (short s : pcm) {
				m = Math.max(m, Math.abs((int) s));
				sum += (double) s * s;
			}
			float peak = m / 32_768.0f;
			float rms = (float) (Math.sqrt(sum / Math.max(pcm.length, 1)) / 32_768.0);
			loudest = Math.max(loudest, peak);
			quietest = Math.min(quietest, peak);
			table.append(String.format(Locale.ROOT, "\t\t\tnew Peak(\"%s\", %.5ff, %.5ff),%n", clip.name, peak, rms));
			if (same) {
				BankPeaks.Peak p = BankPeaks.PEAKS[clip.id];
				same = p.name().equals(clip.name) && Math.abs(p.peak() - peak) < 1e-4f && Math.abs(p.rms() - rms) < 1e-4f;
			}
		}
		if (!same) {
			String report = System.getProperty("wilds.report");
			Path p = Path.of(report == null ? "build/headless/report.txt" : report).resolveSibling("BankPeaks.java");
			Files.createDirectories(p.getParent());
			Files.writeString(p, table.toString());
			fail("BankPeaks is not the recordings' peaks: the table as they decode is in " + p);
			return;
		}
		check(true, f("every recording's peak and RMS are BankPeaks' (peaks %.3f to %.3f of full scale)", quietest, loudest));
	}

	/**
	 * the_limiter_leaves_the_tuned_mix_alone: the loudest storm (every layer at full) and a forest, at the settings'
	 * most (100%), come out the same, tick by tick, with the limiter or without.
	 */
	private static void theLimiterLeavesTheTunedMixAlone() {
		for (Object[] c : new Object[][]{{"the loudest storm", SynthCheck.loudest()}, {"a forest", SynthCheck.forest()}}) {
			String name = (String) c[0];
			Scene scene = with((Scene) c[1], s -> s.master = Soundscape.SOUND_SCALE);
			Run with = run(scene, 12.0f, false, false);
			Run without = run(scene, 12.0f, true, false);
			say(f("  %s at 100%%: peak %.3f heard, %.3f estimated; the limiter at %.3f at the least", name, peak(without.out()),
					without.max(without.estimate()), with.min(with.limit())));
			check(Arrays.equals(with.out(), without.out()) && with.min(with.limit()) == 1.0f,
					f("%s at 100%%: the limiter changes nothing (estimated peak %.3f, under %.1f)", name, without.max(without.estimate()), Synth.LIMIT_OUT));
		}
	}

	/**
	 * an_overload_never_clips: every layer at full, the master at 4, 10 and 100 times the Rust's 1 (10 to 250 times the
	 * settings' most), each voice held to 1 as the engine holds it. Its estimate never goes out over LIMIT_OUT, and what
	 * is heard never past 0.98.
	 */
	private static void anOverloadNeverClips() {
		for (float master : new float[]{4.0f, 10.0f, 100.0f}) {
			Scene scene = with(SynthCheck.loudest(), s -> s.master = master);
			Run r = run(scene, 12.0f, false, false);
			float heard = peak(r.out());
			say(f("  every layer at full, master %.0f: estimated %.2f before, %.4f out; heard peak %.4f; the limiter at %.4f", master,
					r.max(r.estimate()), r.max(r.limited()), heard, r.limit()[r.limit().length - 1]));
			check(SynthCheck.finite(r.out()) && r.max(r.limited()) <= Synth.LIMIT_OUT + 1e-4f && heard <= 0.98f,
					f("master %.0f: never estimated over %.1f, never heard past 0.98 (%.4f)", master, Synth.LIMIT_OUT, heard));
		}
	}

	/** A storm at sea by a waterfall in a forest at night, every river voice running: every bed it can play, at full. */
	static Scene stormAtSea() {
		return scene(s -> {
			s.master = Soundscape.SOUND_SCALE;
			s.wind = 1.0f; s.gust = 1.0f; s.leaves = 1.0f; s.howl = 1.0f;
			s.falls = 1.0f; s.fallsBig = 1.0f; s.fallsClose = 1.0f; s.fallsPan = -0.5f;
			s.shore = 1.0f; s.surf = 1.0f; s.surfPan = 0.6f; s.stormSurf = 1.0f; s.stormPan = 0.6f;
			s.patterLeaves = 1.0f; s.patterRock = 1.0f;
			s.brook = 1.0f; s.babble = 1.0f; s.rush = 1.0f; s.river = 1.0f; s.babblePan = -0.3f; s.rushPan = 0.2f; s.riverPan = -0.8f;
			s.babbleFar = 0.0f; s.rushFar = 0.0f; s.riverFar = 0.0f;
			s.crickets = 1.0f; s.frogs = 1.0f; s.owls = 1.0f; s.dusk = 0.3f; s.temp = 0.6f;
			s.birdsong = Birdsong.COAST;
			s.right = new float[]{1.0f, 0.0f};
		});
	}

	/**
	 * A minute of everything at once: the storm at the settings' most for 20 s, then four times over it (no setting
	 * gives that: an overload made on purpose) for 20 s, then back for 20 s. The estimate never goes out over
	 * LIMIT_OUT; the gain falls at once but never rises faster than the release; and at 100% it is left alone.
	 */
	private static void aMinuteOfEverythingAtOnce() {
		Scene most = stormAtSea();
		Scene over = with(most, s -> s.master = 4.0f * Soundscape.SOUND_SCALE);
		Run r = run(new Synth(), new MixSim(RATE, false), new Scene[]{most, over, most}, 20.0f);
		Synth free = new Synth();
		free.limiter().unlimited(true);
		Run u = run(free, new MixSim(RATE, false), new Scene[]{most, over, most}, 20.0f);
		int n = r.limit().length, third = n / 3;
		float rise = 1.0f - (float) Math.exp(-TICK / Synth.LIMIT_RELEASE);
		boolean slow = true;
		float worstRise = 0.0f;
		for (int t = 1; t < n; t++) {
			float up = r.limit()[t] - r.limit()[t - 1];
			if (up > 0.0f && 1.0f - r.limit()[t - 1] > 1e-3f) {
				worstRise = Math.max(worstRise, up / (1.0f - r.limit()[t - 1]));
			}
			if (up > 0.0f) {
				slow &= up <= (1.0f - r.limit()[t - 1]) * rise + 1e-5f;
			}
		}
		float firstMin = 1.0f, overMin = 1.0f;
		for (int t = 0; t < third; t++) {
			firstMin = Math.min(firstMin, r.limit()[t]);
		}
		for (int t = third; t < 2 * third; t++) {
			overMin = Math.min(overMin, r.limit()[t]);
		}
		float back = r.limit()[n - 1];
		say(f("  a storm at sea by a falls in a forest at night, every river voice: %d voices at once at most", maxVoices(most)));
		say(f("  at 100%%: estimated %.3f (heard %.3f), the limiter at %.3f at the least", max(r.estimate(), 0, third),
				max(r.heard(), 0, third), firstMin));
		say(f("  four times over: estimated %.3f without the limiter, %.3f with (heard %.3f without, %.3f with); the gain %.3f to %.3f",
				max(u.estimate(), third, 2 * third), max(r.limited(), third, 2 * third), max(u.heard(), third, 2 * third),
				max(r.heard(), third, 2 * third), overMin, r.max(r.limit())));
		say(f("  back at 100%%: the gain at %.3f after 20 s; the fastest rise %.3f of the way a tick (the release allows %.3f)", back,
				worstRise, rise));
		check(r.max(r.limited()) <= Synth.LIMIT_OUT + 1e-4f, f("a minute of everything at once never estimated over %.1f (%.4f)", Synth.LIMIT_OUT, r.max(r.limited())));
		check(slow, "the gain never rises faster than LIMIT_RELEASE allows");
		check(overMin < 1.0f, f("four times over, the limiter turns it down (to %.3f)", overMin));
		check(firstMin == 1.0f, "at the settings' most the storm is left alone (the limiter at 1)");
		check(back > 0.999f, f("and let back up once it is over (%.4f)", back));
	}

	private static int maxVoices(Scene scene) {
		MixSim sim = new MixSim(RATE, false);
		Synth synth = new Synth();
		synth.set(scene);
		int most = 0;
		for (int t = 0; t < 200; t++) {
			synth.play(TICK, sim);
			most = Math.max(most, sim.voices.size());
		}
		return most;
	}

	private static float max(float[] a, int from, int to) {
		float m = 0.0f;
		for (int i = from; i < to; i++) {
			m = Math.max(m, a[i]);
		}
		return m;
	}

	/** A meadow at noon (larks, a breeze in the grass, crickets low): untouched, the gain 1 throughout. */
	private static void aQuietPlaceIsUntouched() {
		Consumer<Scene> meadow = s -> {
			s.wind = 0.3f; s.gust = 0.3f; s.leaves = 0.15f; s.birds = 1.0f; s.crickets = 0.3f; s.cicadas = 0.2f; s.temp = 0.6f;
			s.birdsong = Birdsong.OPEN;
			s.right = new float[]{1.0f, 0.0f};
		};
		for (float master : new float[]{Soundscape.DEFAULT_SOUND * Soundscape.SOUND_SCALE, Soundscape.SOUND_SCALE}) {
			Scene s = scene(meadow.andThen(x -> x.master = master));
			Run with = run(s, 20.0f, false, false);
			Run without = run(s, 20.0f, true, false);
			check(with.min(with.limit()) == 1.0f && Arrays.equals(with.out(), without.out()),
					f("a meadow at noon at %.0f%%: untouched, the gain 1 throughout (estimated peak %.3f)", master / Soundscape.SOUND_SCALE * 100.0f,
							with.max(with.estimate())));
		}
	}

	// ---- on a real OpenAL device (from SoundEngineCheck, with its context current) ------------------------------------

	/**
	 * Voices on OpenAL sources, each looping a buffer of silence (nothing is heard, whatever the gain; the listener is
	 * at 0 too). Its gains go to the source as the engine's would ({@code AL_GAIN}, held to 0 to 1). Where a voice is
	 * is never read back (NaN: the sampler keeps its own count), so the same soundscape makes the same voices here and
	 * on {@link Raw}.
	 */
	private static final class AlVoices implements Audio.Voices {
		final int buffer;
		final Map<Long, Integer> sources = new HashMap<>();
		final Map<Long, Float> asked = new HashMap<>();
		long ids;
		int most;

		AlVoices(int buffer) {
			this.buffer = buffer;
		}

		@Override
		public long start(Bank.Clip clip, double at) {
			int s = AL10.alGenSources();
			if (AL10.alGetError() != AL10.AL_NO_ERROR || s == 0) {
				return Audio.NONE;
			}
			AL10.alSourcei(s, AL10.AL_BUFFER, buffer);
			AL10.alSourcei(s, AL10.AL_LOOPING, AL10.AL_TRUE);
			AL10.alSourcef(s, AL10.AL_GAIN, 0.0f);
			AL10.alSourcePlay(s);
			sources.put(++ids, s);
			most = Math.max(most, sources.size());
			return ids;
		}

		@Override
		public void set(long voice, float gain, float pitch, float pan, float air, float send) {
			Integer s = sources.get(voice);
			if (s != null) {
				asked.put(voice, gain);
				AL10.alSourcef(s, AL10.AL_GAIN, Math.clamp(gain, 0.0f, 1.0f));
				AL10.alSourcef(s, AL10.AL_PITCH, Math.clamp(pitch, 0.5f, 2.0f));
				AL10.alSource3f(s, AL10.AL_POSITION, Math.clamp(pan, -1.0f, 1.0f), 0.0f, 0.0f);
			}
		}

		@Override
		public void stop(long voice) {
			Integer s = sources.remove(voice);
			asked.remove(voice);
			if (s != null) {
				AL10.alSourceStop(s);
				AL10.alDeleteSources(s);
			}
		}

		@Override
		public boolean playing(long voice) {
			return sources.containsKey(voice);
		}

		@Override
		public double heard(long voice) {
			return Double.NaN;
		}

		@Override
		public void room(float scale, float ring, float dark, float pre) {
		}

		@Override
		public void stopAll() {
			for (long v : sources.keySet().toArray(new Long[0])) {
				stop(v);
			}
		}
	}

	/** The same voices, only counted: the gains the soundscape asks for with no limiter. */
	private static final class Raw implements Audio.Voices {
		final Map<Long, Float> gains = new HashMap<>();
		long ids;

		@Override
		public long start(Bank.Clip clip, double at) {
			gains.put(++ids, 0.0f);
			return ids;
		}

		@Override
		public void set(long voice, float gain, float pitch, float pan, float air, float send) {
			if (gains.containsKey(voice)) {
				gains.put(voice, gain);
			}
		}

		@Override
		public void stop(long voice) {
			gains.remove(voice);
		}

		@Override
		public boolean playing(long voice) {
			return gains.containsKey(voice);
		}

		@Override
		public double heard(long voice) {
			return Double.NaN;
		}

		@Override
		public void room(float scale, float ring, float dark, float pre) {
		}

		@Override
		public void stopAll() {
			gains.clear();
		}
	}

	/**
	 * Every voice of the storm at once, four times over, on the device's own sources: no OpenAL error, and each source's
	 * gain is the soundscape's own times the limiter's (held to 1, as the engine holds it).
	 */
	static void throughOpenAl() {
		AL10.alGetError();
		AL10.alListenerf(AL10.AL_GAIN, 0.0f);
		int buffer = AL10.alGenBuffers();
		ByteBuffer silence = MemoryUtil.memCalloc(44_100 * 2);
		AL10.alBufferData(buffer, AL10.AL_FORMAT_MONO16, silence, 44_100);
		MemoryUtil.memFree(silence);
		AlVoices al = new AlVoices(buffer);
		Raw raw = new Raw();
		Synth limited = new Synth(), free = new Synth();
		free.limiter().unlimited(true);
		Scene over = with(stormAtSea(), s -> s.master = 4.0f * Soundscape.SOUND_SCALE);
		limited.set(over);
		free.set(over);
		float worst = 0.0f, least = 1.0f;
		int compared = 0;
		boolean same = true;
		for (int t = 0; t < 200; t++) {
			limited.play(TICK, al);
			free.play(TICK, raw);
			float g = limited.limiter().limit();
			least = Math.min(least, g);
			for (Map.Entry<Long, Integer> e : al.sources.entrySet()) {
				Float want = raw.gains.get(e.getKey());
				if (want == null || !al.asked.containsKey(e.getKey())) {
					same = false;
					continue;
				}
				float on = AL10.alGetSourcef(e.getValue(), AL10.AL_GAIN);
				worst = Math.max(worst, Math.abs(on - Math.clamp(want * g, 0.0f, 1.0f)));
				compared++;
			}
		}
		int error = AL10.alGetError();
		al.stopAll();
		AL10.alDeleteBuffers(buffer);
		AL10.alListenerf(AL10.AL_GAIN, 1.0f);
		say(f("  the storm four times over on OpenAL: %d sources at once at most, the limiter down to %.3f, %d gains compared, off by %.1e at most",
				al.most, least, compared, worst));
		check(error == AL10.AL_NO_ERROR, "many voices at once through the limiter: no OpenAL error");
		check(same && compared > 0 && worst < 1e-5f && least < 0.9f,
				"each source's gain on the device is the soundscape's times the limiter's (the same voices with and without it)");
	}
}
