package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.say;

import horizons.wilds.audio.Soundscape;
import horizons.wilds.audio.Synth;
import horizons.wilds.audio.Synth.Scene;

/**
 * How loud the soundscape comes out of OpenAL itself, against the mix it means ({@link MixSim}, the stand-in that the
 * soundscape's loudness checks hear, and whose levels match the Rust's). The same synth, the same places, at the
 * default setting, played once through each: what OpenAL's panning, its EFX filters and its mixing do to the level.
 */
final class LoudnessCheck {
	private static final float SECONDS = 10.0f;

	private LoudnessCheck() {
	}

	static void run() {
		AlLoop al;
		try {
			al = AlLoop.open();
		} catch (RuntimeException | LinkageError e) {
			say("  (no OpenAL loopback here: " + e + ")");
			return;
		}
		if (al == null) {
			say("  (no OpenAL loopback device here)");
			return;
		}
		float worst = 0.0f;
		try (al) {
			float volume = Soundscape.DEFAULT_SOUND * Soundscape.SOUND_SCALE;
			for (Soundscape.Preview p : Soundscape.previews()) {
				Scene scene = Soundscape.scene(SynthCheck.previewEnv(p), volume, 0.0f);
				float meant = level(scene, null, false);
				float heard = level(scene, al, false);
				float db = (float) (20.0 * Math.log10(Math.max(heard, 1e-9) / Math.max(meant, 1e-9)));
				// (the echo's own share: the whole less the dry, in power)
				float echoMeant = echo(meant, level(scene, null, true));
				float echoHeard = echo(heard, level(scene, al, true));
				say(String.format("  %-22s meant %.4f rms, OpenAL %.4f rms: %+.1f dB; the echo's share %.4f meant, %.4f heard", p.name(),
						meant, heard, db, echoMeant, echoHeard));
				if (meant > 1e-4f) {
					worst = Math.max(worst, Math.abs(db));
				}
			}
		}
		check(worst < 0.5f, String.format("through OpenAL itself each place is within 0.5 dB of the mix the soundscape means (at most %.1f dB off)", worst));
		// (RC1: straight ahead, cos/sin rounded a hair over 1 and missed the table, so a centred voice lost its 1.5 dB)
		float ahead = horizons.wilds.audio.Panning.engine(0.0f).gain();
		check(Math.abs(ahead - 1.187f) < 0.002f, String.format("a voice straight ahead is made up to the Rust's power (gain %.3f)", ahead));
	}

	/** The echo's share of a level, from the whole and the dry (in power). */
	private static float echo(float whole, float dry) {
		return (float) Math.sqrt(Math.max((double) whole * whole - (double) dry * dry, 0.0));
	}

	/** The RMS of both ears over the last half of {@link #SECONDS} of a new synth playing {@code scene} (dry: no echo). */
	private static float level(Scene scene, AlLoop al, boolean dry) {
		Synth synth = new Synth();
		MixSim sim = new MixSim(SynthCheck.RATE, false);
		sim.dry = dry;
		if (al != null) {
			al.dry = dry;
		}
		int ticks = Math.round(SECONDS / SynthCheck.TICK);
		int frames = SynthCheck.FRAMES;
		float[] out = new float[ticks * frames * 2];
		synth.set(scene);
		for (int t = 0; t < ticks; t++) {
			if (al == null) {
				synth.play(SynthCheck.TICK, sim);
				sim.render(out, t * frames, frames);
			} else {
				synth.play(SynthCheck.TICK, al);
				al.render(out, t * frames, frames);
			}
		}
		if (al != null) {
			al.stopAll();
		}
		return SynthCheck.rms(out, out.length / 2);
	}
}
