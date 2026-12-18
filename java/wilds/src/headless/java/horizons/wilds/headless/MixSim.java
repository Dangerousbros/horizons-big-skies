package horizons.wilds.headless;

import horizons.wilds.audio.Audio;
import horizons.wilds.audio.Bank;
import horizons.wilds.audio.Sampler;
import java.io.ByteArrayInputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.ShortBuffer;
import java.util.HashMap;
import java.util.Map;
import net.minecraft.client.sounds.JOrbisAudioStream;

/**
 * The game's sound engine as the soundscape's checks hear it: each voice reads its recording (decoded by the game's own
 * decoder, as the engine does) from where it started, at its pitch, through its air (the Rust's one-pole at the
 * cutoff, which the engine's EFX low-pass stands for), panned at equal power, at the gain last set (held between
 * ticks, as the engine holds it); and what each sends goes to a model of the Rust's echo ({@link EchoModel}), set to
 * the room the soundscape hands the engine. A linear mix, as the engine's (no soft edge: the soundscape estimates
 * that itself).
 *
 * <p>{@link #unclamped}: the engine holds a voice's gain to 1; the Rust's loudness tests ran at a master of 1, two and a
 * half times the settings' most, where some beds want more, so those checks hear the gains as asked.
 */
final class MixSim implements Audio.Voices {
	static final class V {
		Bank.Clip clip;
		short[] pcm;
		double pos;
		float gain, pitch = 1.0f, pan, air, send;
		float low;
		boolean playing = true;
	}

	final float rate;
	final Map<Long, V> voices = new HashMap<>();
	final EchoModel echo;
	long ids;
	boolean unclamped;
	/** Nothing sent to the echo (to tell its share from the rest). */
	boolean dry;
	/** The loudest gain any voice was asked for. */
	float mostAsked;
	private float[] send = new float[0];

	MixSim(float rate, boolean unclamped) {
		this.rate = rate;
		this.unclamped = unclamped;
		this.echo = new EchoModel(rate);
	}

	@Override
	public long start(Bank.Clip clip, double at) {
		V v = new V();
		v.clip = clip;
		v.pcm = Pcm.of(clip.name);
		v.pos = at * clip.rate;
		voices.put(++ids, v);
		return ids;
	}

	@Override
	public void set(long voice, float gain, float pitch, float pan, float air, float send) {
		V v = voices.get(voice);
		if (v != null) {
			mostAsked = Math.max(mostAsked, gain);
			v.gain = unclamped ? Math.max(gain, 0.0f) : Math.clamp(gain, 0.0f, 1.0f);
			v.pitch = Math.clamp(pitch, 0.5f, 2.0f);
			v.pan = pan;
			v.air = air;
			v.send = dry ? 0.0f : Math.clamp(send, 0.0f, 1.0f);
		}
	}

	@Override
	public void stop(long voice) {
		voices.remove(voice);
	}

	@Override
	public boolean playing(long voice) {
		V v = voices.get(voice);
		return v != null && v.playing;
	}

	@Override
	public double heard(long voice) {
		V v = voices.get(voice);
		return v == null ? Double.NaN : v.pos / v.clip.rate;
	}

	@Override
	public void room(float scale, float ring, float dark, float pre) {
		echo.room(scale, ring, dark, pre);
	}

	@Override
	public void stopAll() {
		voices.clear();
	}

	/** Plays {@code frames} frames into {@code out} (left and right by turns) from {@code at} (a frame). */
	void render(float[] out, int at, int frames) {
		if (send.length < frames) {
			send = new float[frames];
		}
		java.util.Arrays.fill(send, 0, frames, 0.0f);
		for (V v : voices.values()) {
			if (!v.playing || v.pcm == null) {
				continue;
			}
			float angle = (v.pan + 1.0f) * (float) Math.PI * 0.25f;
			float gl = (float) Math.cos(angle) * v.gain, gr = (float) Math.sin(angle) * v.gain, gs = v.gain * v.send;
			float pole = v.air > 0.0f ? 1.0f - (float) Math.exp(-2.0 * Math.PI * Math.min(v.air, rate * 0.45f) / rate) : 1.0f;
			double step = v.clip.rate / rate * v.pitch;
			for (int i = 0; i < frames; i++) {
				if (v.pos >= v.pcm.length - 1) {
					v.playing = false;
					break;
				}
				float s = Sampler.hermite(v.pcm, v.pos);
				v.low += (s - v.low) * pole;
				int k = 2 * (at + i);
				out[k] += v.low * gl;
				out[k + 1] += v.low * gr;
				send[i] += v.low * gs;
				v.pos += step;
			}
		}
		float[] e = new float[2];
		for (int i = 0; i < frames; i++) {
			echo.run(send[i], e);
			int k = 2 * (at + i);
			out[k] += e[0];
			out[k + 1] += e[1];
		}
	}

	/** The recordings decoded (the game's decoder), kept for every check. */
	static final class Pcm {
		private static final Map<String, short[]> CACHE = new HashMap<>();

		static synchronized short[] of(String name) {
			return CACHE.computeIfAbsent(name, Pcm::decode);
		}

		private static short[] decode(String name) {
			try (JOrbisAudioStream in = new JOrbisAudioStream(new ByteArrayInputStream(HeadlessCheck.resourceBytes("assets/wilds/sounds/" + name + ".ogg")))) {
				ByteBuffer b = in.readAll();
				ShortBuffer s = b.order(ByteOrder.nativeOrder()).asShortBuffer();
				short[] pcm = new short[s.remaining()];
				s.get(pcm);
				return pcm;
			} catch (Exception e) {
				throw new IllegalStateException("decoding " + name, e);
			}
		}
	}
}
