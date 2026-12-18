package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.say;

import horizons.wilds.audio.Audio;
import horizons.wilds.audio.Bank;
import horizons.wilds.audio.Sampler;
import java.util.Locale;

/**
 * The sampler (Sampler, a port of sampler.rs onto the sound engine) against a stand-in engine ({@link SimVoices}):
 * sampler.rs's two tests, with the same numbers, and what the engine adds (voices started in the file's first third,
 * crossings held to two voices a head, a dropped voice started again, a silent bed letting go). And the bridge
 * (Audio): letting every voice go after four seconds with nothing to hear.
 */
final class SamplerCheck {
	private SamplerCheck() {
	}

	private static final float RATE = 48_000.0f;
	private static final float TICK = 0.05f;

	static void run() {
		dice();
		aBedCrossesOverWithoutADip();
		aWideBedIsTwoHeads();
		aShotPlaysOnceFromItsSide();
		theMaths();
		letGo();
	}

	/** The generator, as the Rust's: 1000 draws from seed 7, the same bits (rustc on the Rust's code, 2026-12-16). */
	private static void dice() {
		Sampler.Dice d = new Sampler.Dice(7);
		long x = 0;
		for (int i = 0; i < 1000; i++) {
			x = x * 31 + (Float.floatToRawIntBits(d.unit()) & 0xFFFFFFFFL);
		}
		check(x == 0x2a6bb6149f0f5954L && Integer.toUnsignedLong(d.state) == 3443389508L,
				String.format(Locale.ROOT, "Dice draws the Rust's numbers (%016x, %d)", x, Integer.toUnsignedLong(d.state)));
	}

	private static Bank.Clip noise(SimVoices sim, String name, int frames, float fade) {
		Sampler.Dice d = new Sampler.Dice(7);
		short[] pcm = new short[frames];
		for (int i = 0; i < frames; i++) {
			pcm[i] = (short) (int) ((d.unit() * 2.0f - 1.0f) * 16_000.0f);
		}
		sim.pcm.put(name, pcm);
		return new Bank.Clip(name, 0, RATE, frames, false, fade);
	}

	/** a_bed_crosses_over_without_a_dip: steady noise, whose loop's crossing shows as a dip in level if the gains are wrong. */
	private static void aBedCrossesOverWithoutADip() {
		SimVoices sim = new SimVoices(RATE);
		Bank.Clip c = noise(sim, "test", 48_000 * 3, 0.5f);
		Sampler.Bed bed = new Sampler.Bed();
		Sampler.Dice dice = new Sampler.Dice(3);
		Sampler.Play play = new Sampler.Play(0.7f, 0.7f, false, 0.0f, 0.0f, 1.0f);
		int frames = (int) (TICK * RATE);
		float[] l = new float[frames], r = new float[frames];
		java.util.List<Float> levels = new java.util.ArrayList<>();
		boolean finite = true;
		int mostVoices = 0;
		for (int t = 0; t < 1000; t++) {
			bed.add(c, TICK, play, dice, sim);
			mostVoices = Math.max(mostVoices, sim.playingNow());
			java.util.Arrays.fill(l, 0.0f);
			java.util.Arrays.fill(r, 0.0f);
			sim.render(l, r);
			// (blocks of 480 frames, as the Rust measured)
			for (int b = 0; b + 480 <= frames; b += 480) {
				double sum = 0;
				for (int i = b; i < b + 480; i++) {
					sum += l[i] * l[i];
					finite &= Float.isFinite(l[i]);
				}
				levels.add((float) Math.sqrt(sum / 480));
			}
		}
		// (past the first tick)
		java.util.List<Float> body = levels.subList(frames / 480, levels.size());
		double mean = body.stream().mapToDouble(Float::doubleValue).sum() / body.size();
		double low = body.stream().mapToDouble(Float::doubleValue).min().orElse(0);
		double dip = 20.0 * Math.log10(low / mean);
		say(String.format(Locale.ROOT, "  a 3 s bed looped for 50 s: %d passes, its deepest dip %.2f dB", sim.starts.size(), dip));
		check(dip > -2.5, String.format(Locale.ROOT, "a bed crosses over without a dip (%.1f dB; the Rust's bound -2.5)", dip));
		check(finite, "and every sample is finite");
		check(sim.starts.size() >= 15, "it looped (" + sim.starts.size() + " passes in 50 s of a 3 s file)");
		check(sim.starts.stream().allMatch(s -> s >= 0 && s < c.seconds / 3.0), "each pass starts in the file's first third");
		check(mostVoices <= 2, "a head is never more than two voices (the outgoing and the incoming): " + mostVoices);
		// (a voice the engine dropped: the bed starts afresh)
		sim.stopAll();
		bed.add(c, TICK, play, dice, sim);
		check(sim.playingNow() == 1, "a bed whose voice was dropped starts again");
	}

	private static void aWideBedIsTwoHeads() {
		SimVoices sim = new SimVoices(RATE);
		Bank.Clip c = noise(sim, "wide", 48_000 * 4, 1.0f);
		Sampler.Bed bed = new Sampler.Bed();
		Sampler.Dice dice = new Sampler.Dice(5);
		int most = 0;
		float[] l = new float[(int) (TICK * RATE)], r = new float[(int) (TICK * RATE)];
		double el = 0, er = 0, cross = 0;
		for (int t = 0; t < 400; t++) {
			bed.add(c, TICK, new Sampler.Play(0.6f, 0.6f, true, 0.0f, 0.0f, 1.0f), dice, sim);
			most = Math.max(most, sim.playingNow());
			java.util.Arrays.fill(l, 0.0f);
			java.util.Arrays.fill(r, 0.0f);
			sim.render(l, r);
			for (int i = 0; i < l.length; i++) {
				el += l[i] * l[i];
				er += r[i] * r[i];
				cross += l[i] * r[i];
			}
		}
		double corr = cross / Math.sqrt(el * er);
		check(most >= 2 && most <= 4, "a wide bed is two heads, one an ear (" + most + " voices at most)");
		check(Math.abs(corr) < 0.2, String.format(Locale.ROOT, "its ears hear different passes (correlation %.2f)", corr));
		check(Math.abs(10 * Math.log10(el / er)) < 1.0, "and both as loud");
		// silent: after two seconds it lets go (its first silent tick ramps it down, as the Rust's block did)
		for (int t = 0; t < 39; t++) {
			bed.add(c, TICK, new Sampler.Play(0.0f, 0.0f, true, 0.0f, 0.0f, 1.0f), dice, sim);
		}
		check(sim.playingNow() >= 2 && sim.voices.values().stream().allMatch(v -> v.gain == 0.0f), "a bed silent for under two seconds keeps its voices, at gain 0");
		for (int t = 0; t < 4; t++) {
			bed.add(c, TICK, new Sampler.Play(0.0f, 0.0f, true, 0.0f, 0.0f, 1.0f), dice, sim);
		}
		check(sim.playingNow() == 0 && bed.voices() == 0, "a bed silent for two seconds lets its voices go");
		bed.add(c, TICK, new Sampler.Play(0.5f, 0.5f, true, 0.0f, 0.0f, 1.0f), dice, sim);
		check(sim.playingNow() == 2, "and starts afresh when it is heard");
		// a bed from somewhere: one head, to one side
		bed.add(c, TICK, new Sampler.Play(0.2f, 0.9f, false, Sampler.air(0.3f), 0.0f, 1.0f), dice, sim);
		bed.add(c, TICK, new Sampler.Play(0.2f, 0.9f, false, Sampler.air(0.3f), 0.0f, 1.0f), dice, sim);
		SimVoices.V v = sim.voices.values().stream().filter(x -> x.playing).findFirst().orElseThrow();
		check(sim.playingNow() == 1 && v.pan > 0.4f && Math.abs(v.gain - (float) Math.hypot(0.2, 0.9)) < 1e-4f,
				String.format(Locale.ROOT, "a bed from somewhere is one head on its side (pan %.2f, gain %.3f)", v.pan, v.gain));
	}

	/** a_shot_plays_once_from_its_side */
	private static void aShotPlaysOnceFromItsSide() {
		SimVoices sim = new SimVoices(RATE);
		short[] pcm = new short[4800];
		for (int i = 0; i < pcm.length; i++) {
			pcm[i] = (short) (i % 2 == 0 ? 8000 : -8000);
		}
		sim.pcm.put("shot", pcm);
		Bank.Clip[] clips = {new Bank.Clip("shot", 0, RATE, 4800, true, 0.0f)};
		Sampler.Shots shots = new Sampler.Shots();
		shots.fire(clips, new Sampler.Fire(0, 1.0f, 1.0f, new Sampler.Place.World(1.0f, 0.0f), 0.0f, 0.0f, 0.0f));
		float[] l = new float[9600], r = new float[9600];
		shots.add(clips, new float[]{1.0f, 0.0f}, 1.0f, 0.2f, sim);
		sim.render(l, r);
		check(e(r) > 4.0 * e(l), "a shot from the right is heard on the right");
		check(shots.playing() == 0, "over once played");
		boolean quiet = true;
		for (int i = 6000; i < l.length; i++) {
			quiet &= l[i] == 0.0f;
		}
		check(quiet, "and silent after its end");
		// turning round puts it on the left
		shots.fire(clips, new Sampler.Fire(0, 1.0f, 1.0f, new Sampler.Place.World(1.0f, 0.0f), 0.0f, 0.0f, 0.0f));
		float[] l2 = new float[9600], r2 = new float[9600];
		shots.add(clips, new float[]{-1.0f, 0.0f}, 1.0f, 0.2f, sim);
		sim.render(l2, r2);
		check(e(l2) > 4.0 * e(r2), "turned round, it is on the left");
		// a full pool: the quietest gives way
		Sampler.Shots full = new Sampler.Shots();
		for (int i = 0; i < Sampler.SHOTS; i++) {
			full.fire(clips, new Sampler.Fire(0, 1.0f, 0.5f + i * 0.01f, new Sampler.Place.Pan(0.0f), 0.0f, 0.0f, 0.0f));
		}
		full.add(clips, new float[]{1.0f, 0.0f}, 1.0f, 0.0f, sim);
		full.fire(clips, new Sampler.Fire(0, 1.0f, 0.9f, new Sampler.Place.Pan(0.0f), 0.0f, 0.0f, 0.0f));
		int before = sim.playingNow();
		full.add(clips, new float[]{1.0f, 0.0f}, 1.0f, 0.0f, sim);
		check(full.playing() == Sampler.SHOTS && sim.playingNow() == before, "with every voice busy the quietest gives way (" + Sampler.SHOTS + " voices)");
		// a cave's drip is never in one ear alone
		Sampler.Shots cave = new Sampler.Shots();
		SimVoices s2 = new SimVoices(RATE);
		s2.pcm.put("shot", pcm);
		cave.fire(clips, new Sampler.Fire(0, 1.0f, 1.0f, new Sampler.Place.Within(1.0f, 0.0f, 0.35f), 0.0f, 0.0f, 0.005f));
		cave.add(clips, new float[]{1.0f, 0.0f}, 1.0f, 0.0f, s2);
		float[] lr = Sampler.ears(new float[]{0.35f, 0.0f}, new float[]{1.0f, 0.0f});
		SimVoices.V v = s2.voices.values().iterator().next();
		check(Math.abs(v.pan - Sampler.pan(lr[0], lr[1])) < 1e-5f && lr[1] / lr[0] < 1.65f,
				String.format(Locale.ROOT, "a cave's one-shot is never in one ear alone (one ear %.2f times the other)", lr[1] / lr[0]));
	}

	private static double e(float[] x) {
		double s = 0;
		for (float v : x) {
			s += v * v;
		}
		return s;
	}

	private static void theMaths() {
		boolean back = true;
		for (int i = -100; i <= 100; i++) {
			float p = i / 100.0f;
			float[] lr = Sampler.ears(new float[]{p, 0.0f}, new float[]{1.0f, 0.0f});
			back &= Math.abs(Sampler.pan(lr[0], lr[1]) - p * 0.85f) < 1e-5f && Math.abs(Math.hypot(lr[0], lr[1]) - 1.0) < 1e-6;
		}
		check(back, "ears is equal power, and pan turns it back to its own pan (held to 0.85)");
		check(Math.abs(Sampler.air(1.0f) - 18_000.0f) < 1.0f && Math.abs(Sampler.air(0.0f) - 1500.0f) < 0.01f,
				"the air: 18 kHz near, 1.5 kHz far");
		check(Sampler.gainHf(0.0f) == 1.0f && Math.abs(Sampler.gainHf(5000.0f) - (float) Math.sqrt(0.5)) < 1e-6f
						&& Sampler.gainHf(1500.0f) < Sampler.gainHf(18_000.0f),
				String.format(Locale.ROOT, "the engine's low-pass: none open, -3 dB at its cutoff (5 kHz: %.3f at 1.5 kHz, %.3f at 18 kHz)",
						Sampler.gainHf(1500.0f), Sampler.gainHf(18_000.0f)));
	}

	private static void letGo() {
		SimVoices sim = new SimVoices(RATE);
		Bank.Clip c = noise(sim, "bed", 48_000 * 2, 0.5f);
		Sampler.Bed bed = new Sampler.Bed();
		Sampler.Dice dice = new Sampler.Dice(9);
		Audio audio = Audio.start(sim);
		audio.set((dt, voices) -> bed.add(c, dt, new Sampler.Play(0.5f, 0.5f, false, 0.0f, 0.0f, 1.0f), dice, voices));
		audio.tick(TICK, 1.0f);
		check(sim.playingNow() == 1, "the bridge plays the mix");
		for (int t = 0; t < 60; t++) {
			audio.tick(TICK, 1.0f);
		}
		for (int t = 0; t < 79; t++) {
			audio.tick(TICK, 0.0f);
		}
		check(sim.stopAlls == 0, "with nothing to hear, it holds on for four seconds");
		audio.tick(TICK, 0.0f);
		audio.tick(TICK, 0.0f);
		check(sim.stopAlls == 1 && sim.playingNow() == 0, "then lets every voice go");
		audio.tick(TICK, 0.5f);
		check(sim.playingNow() == 1, "and the bed starts afresh when there is something to hear");
		audio.stop();
		check(sim.playingNow() == 0, "leaving the world lets every voice go");
		// no channel free: nothing plays, nothing breaks, and it tries again
		sim.refuse = true;
		audio.tick(TICK, 1.0f);
		check(sim.playingNow() == 0, "with no channel free nothing plays");
		sim.refuse = false;
		audio.tick(TICK, 1.0f);
		check(sim.playingNow() == 1, "and it plays as soon as one is");
	}
}
