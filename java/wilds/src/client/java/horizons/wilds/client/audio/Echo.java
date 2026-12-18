package horizons.wilds.client.audio;

import horizons.wilds.audio.Sampler;
import horizons.wilds.audio.Synth;
import org.lwjgl.openal.AL;
import org.lwjgl.openal.AL10;
import org.lwjgl.openal.AL11;
import org.lwjgl.openal.ALC10;
import org.lwjgl.openal.ALCapabilities;
import org.lwjgl.openal.EXTEfx;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * The echo and the air, on the game's own OpenAL device: an EFX reverb in an auxiliary effect slot that Wilds' voices
 * send to, and a low-pass on each voice's direct path. On Horizon both were the mod's own DSP (synth.rs {@code Reverb},
 * sampler.rs's one-pole low-pass); on Java they are OpenAL's, as Sound Physics does it.
 *
 * <ul>
 *   <li>The room ({@link #setRoom}) is a size, how long the tail rings, how dark it is and the first reflection's wait,
 *   as synth.rs's {@code Echoing}; room.rs and synth.rs's port decide the numbers. {@link #reverb} turns them into
 *   the EFX reverb's own.</li>
 *   <li>Each voice's air is a low-pass on its direct path ({@link Sampler#gainHf}: the Rust's one-pole at the cutoff,
 *   read at EFX's 5 kHz), and its send the gain of its path to the slot (dulled by the same air).</li>
 *   <li>The device is the game's (its context is current for the whole process). If the device has no EFX
 *   ({@code ALC_EXT_EFX}), there is no echo and no air: said once in the log, and the voices play dry.</li>
 *   <li>When the game opens another device (the player picks one, or it is unplugged), its context is new: the slot
 *   and filters are made again on it.</li>
 * </ul>
 *
 * <p>Everything but {@link #setRoom} runs on the sound thread (the engine's executor), inside a channel's action.
 */
public final class Echo {
	private static final Logger LOG = LoggerFactory.getLogger("wilds");

	private Echo() {
	}

	/** The room as the soundscape gives it (any thread); applied on the sound thread at the next voice's update. */
	private static volatile float[] room = {1.0f, 0.5f, 0.28f, 0.0f};
	private static volatile int roomVersion;

	// (the sound thread's)
	private static long context;
	private static boolean available;
	private static boolean said;
	private static int errors;
	private static int slot;
	private static int effect;
	private static int direct;
	private static int wet;
	private static int roomApplied = -1;

	/**
	 * The room: its size ({@code scale}, 1 an ordinary room), how long it rings (s to fall 60 dB), how dark its tail
	 * (0 bright to 1 dark) and its first reflection's wait (s).
	 */
	public static void setRoom(float scale, float ring, float dark, float pre) {
		room = new float[]{scale, ring, dark, pre};
		roomVersion++;
	}

	/** The EFX reverb's settings for a room. */
	public record Reverb(float decayTime, float decayHfRatio, float reflectionsDelay, float lateReverbDelay, float density, float diffusion) {
	}

	/**
	 * The EFX reverb's level, set so its tail is as loud as the Rust's echo: with EFX's defaults (0.32 overall, 1.26 the
	 * late reverb) a cave's echo came out of OpenAL some 16 dB under the Rust's, the cave 5 dB quiet in all
	 * ({@code LoudnessCheck}, which measures it through OpenAL's own loopback device). The overall gain at its most, the
	 * rest on the late reverb (the Rust's echo is all tail).
	 */
	public static final float REVERB_GAIN = 1.0f;
	public static final float LATE_GAIN = 2.8f;

	/** The rate the Rust's echo ran at (the sound card's, 48 kHz as a rule): its damping is per sample. */
	static final float RUST_RATE = 48_000.0f;

	/**
	 * A room as the EFX reverb takes it: synth.rs's {@code Reverb} (eight combs an ear, each damped by a one-pole in its
	 * loop, then four all-passes, Freeverb's shape) mapped onto the EFX reverb's parameters, each held to EFX's range.
	 *
	 * <ul>
	 *   <li><b>Decay time</b> is the ring: the Rust set each comb's feedback so the tail falls 60 dB in {@code ring}
	 *   seconds ({@code 10^(-3 len / ring)}, held to 0.97), which is what EFX's decay time (RT60 at low frequencies)
	 *   means. With the 0.97 hold, the time the combs really ring.</li>
	 *   <li><b>Decay HF ratio</b> is the Rust's damping worked out at EFX's reference, 5 kHz: each pass round a comb
	 *   (its mean length, {@link Synth#COMBS_MS} times {@code scale}) the one-pole ({@code damp = out (1 - dark) + damp
	 *   dark}) keeps {@code |H| = (1 - dark) / |1 - dark e^(-jw)|} of 5 kHz, so the treble falls faster than the bass by
	 *   that much a pass: its RT60 over the bass's.</li>
	 *   <li><b>Reflections delay</b> is the Rust's first sound out of the echo: its pre-delay, then the shortest comb's
	 *   first round (25.3 ms times the scale). The Rust had no early reflections of their own; EFX's (its default gain,
	 *   0.05) are left quiet.</li>
	 *   <li><b>Late reverb delay</b> (after the reflections) is from the shortest comb's first return to the combs' mean,
	 *   where the bulk of the Rust's tail begins.</li>
	 *   <li><b>Density</b>: OpenAL Soft sizes its late reverb's lines by the density (its stand-in for the room's size),
	 *   so the Rust's scale (0.7 a tunnel's to 2.6 a great cavern's) is mapped onto it, 0.25 to 1: a tunnel's tail
	 *   tight, a cavern's spacious, never the most coloured setting.</li>
	 *   <li><b>Diffusion</b> 1: four all-passes at 0.5 smear the Rust's tail fully.</li>
	 * </ul>
	 *
	 * <p>The level: each voice's send carries the Rust's wet level ({@code Synth}), and the reverb's own gains
	 * ({@link #REVERB_GAIN}, {@link #LATE_GAIN}) are set so OpenAL Soft's echo is as loud as the Rust's, measured
	 * through a loopback device ({@code LoudnessCheck}).
	 */
	public static Reverb reverb(float scale, float ring, float dark, float pre) {
		float[] ms = Synth.COMBS_MS;
		float mean = 0.0f;
		for (float m : ms) {
			mean += m;
		}
		mean /= ms.length;
		float len = mean / 1000.0f * scale;
		float g = Math.min((float) Math.pow(10.0, -3.0 * len / Math.max(ring, 0.05f)), 0.97f);
		// (the time the combs really ring, the feedback held to 0.97)
		float decay = -3.0f * len / (float) Math.log10(g);
		double w = 2.0 * Math.PI * Sampler.HF_REFERENCE / RUST_RATE;
		double d = Math.clamp(dark, 0.0f, 0.999f);
		double h = (1.0 - d) / Math.sqrt(1.0 - 2.0 * d * Math.cos(w) + d * d);
		float decayHf = -3.0f * len / (float) Math.log10(g * h);
		float shortest = ms[0] / 1000.0f * scale;
		return new Reverb(
				Math.clamp(decay, 0.1f, 20.0f),
				Math.clamp(decayHf / decay, 0.1f, 2.0f),
				Math.clamp(pre + shortest, 0.0f, 0.3f),
				Math.clamp(len - shortest, 0.0f, 0.1f),
				Math.clamp(0.25f + 0.75f * (scale - 0.7f) / (Synth.SCALE_MAX - 0.7f), 0.0f, 1.0f),
				1.0f);
	}

	/** On the sound thread: whether the echo is there (made on the current device's context if it isn't yet). */
	public static boolean ready() {
		long now = ALC10.alcGetCurrentContext();
		if (now != context) {
			context = now;
			available = now != 0 && make(now);
			roomApplied = -1;
		}
		if (available && roomApplied != roomVersion) {
			roomApplied = roomVersion;
			float[] r = room;
			Reverb v = reverb(r[0], r[1], r[2], r[3]);
			EXTEfx.alEffectf(effect, EXTEfx.AL_REVERB_DECAY_TIME, v.decayTime());
			EXTEfx.alEffectf(effect, EXTEfx.AL_REVERB_DECAY_HFRATIO, v.decayHfRatio());
			EXTEfx.alEffectf(effect, EXTEfx.AL_REVERB_REFLECTIONS_DELAY, v.reflectionsDelay());
			EXTEfx.alEffectf(effect, EXTEfx.AL_REVERB_LATE_REVERB_DELAY, v.lateReverbDelay());
			EXTEfx.alEffectf(effect, EXTEfx.AL_REVERB_DENSITY, v.density());
			EXTEfx.alEffectf(effect, EXTEfx.AL_REVERB_DIFFUSION, v.diffusion());
			// (the slot takes a copy of the effect as it is attached)
			EXTEfx.alAuxiliaryEffectSloti(slot, EXTEfx.AL_EFFECTSLOT_EFFECT, effect);
			error("the room");
		}
		return available;
	}

	private static boolean make(long ctx) {
		try {
			long device = ALC10.alcGetContextsDevice(ctx);
			ALCapabilities caps = AL.getCapabilities();
			if (!ALC10.alcIsExtensionPresent(device, "ALC_EXT_EFX") || !caps.ALC_EXT_EFX) {
				once("the sound device has no EFX: Wilds' echo and air are off, its sounds play dry");
				return false;
			}
			AL10.alGetError();
			slot = EXTEfx.alGenAuxiliaryEffectSlots();
			effect = EXTEfx.alGenEffects();
			EXTEfx.alEffecti(effect, EXTEfx.AL_EFFECT_TYPE, EXTEfx.AL_EFFECT_REVERB);
			EXTEfx.alEffectf(effect, EXTEfx.AL_REVERB_GAIN, REVERB_GAIN);
			EXTEfx.alEffectf(effect, EXTEfx.AL_REVERB_LATE_REVERB_GAIN, LATE_GAIN);
			direct = EXTEfx.alGenFilters();
			EXTEfx.alFilteri(direct, EXTEfx.AL_FILTER_TYPE, EXTEfx.AL_FILTER_LOWPASS);
			wet = EXTEfx.alGenFilters();
			EXTEfx.alFilteri(wet, EXTEfx.AL_FILTER_TYPE, EXTEfx.AL_FILTER_LOWPASS);
			EXTEfx.alAuxiliaryEffectSlotf(slot, EXTEfx.AL_EFFECTSLOT_GAIN, 1.0f);
			int e = AL10.alGetError();
			if (e != AL10.AL_NO_ERROR) {
				once("the sound device refused Wilds' echo (OpenAL error " + e + "): its sounds play dry");
				return false;
			}
			LOG.info("[wilds] the echo and the air are on the sound device's EFX");
			return true;
		} catch (RuntimeException | LinkageError e) {
			once("no EFX for Wilds' echo and air (" + e + "): its sounds play dry");
			return false;
		}
	}

	/**
	 * On the sound thread: a voice's source heard through the air ({@code air} Hz, 0 for none) and sending
	 * {@code send} of itself to the echo.
	 */
	public static void apply(int source, float air, float send) {
		if (!ready()) {
			return;
		}
		float hf = Sampler.gainHf(air);
		EXTEfx.alFilterf(direct, EXTEfx.AL_LOWPASS_GAIN, 1.0f);
		EXTEfx.alFilterf(direct, EXTEfx.AL_LOWPASS_GAINHF, hf);
		// (a source takes a copy of the filter as it is attached, so the one filter serves every voice)
		AL10.alSourcei(source, EXTEfx.AL_DIRECT_FILTER, direct);
		if (send > 0.0f) {
			EXTEfx.alFilterf(wet, EXTEfx.AL_LOWPASS_GAIN, Math.clamp(send, 0.0f, 1.0f));
			EXTEfx.alFilterf(wet, EXTEfx.AL_LOWPASS_GAINHF, hf);
			AL11.alSource3i(source, EXTEfx.AL_AUXILIARY_SEND_FILTER, slot, 0, wet);
		} else {
			AL11.alSource3i(source, EXTEfx.AL_AUXILIARY_SEND_FILTER, EXTEfx.AL_EFFECTSLOT_NULL, 0, EXTEfx.AL_FILTER_NULL);
		}
		error("a voice's air and echo");
	}

	private static void error(String what) {
		int e = AL10.alGetError();
		if (e != AL10.AL_NO_ERROR) {
			errors++;
			once("OpenAL error " + e + " setting " + what);
		}
	}

	/** How many OpenAL errors the echo has met (the headless check wants none). */
	public static int errors() {
		return errors;
	}

	private static void once(String message) {
		if (!said) {
			said = true;
			LOG.warn("[wilds] {}", message);
		}
	}
}
