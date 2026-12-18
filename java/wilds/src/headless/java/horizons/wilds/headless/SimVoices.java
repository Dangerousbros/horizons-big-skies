package horizons.wilds.headless;

import horizons.wilds.audio.Audio;
import horizons.wilds.audio.Bank;
import horizons.wilds.audio.Sampler;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * A stand-in for the game's sound engine, for the headless checks: each voice reads its clip's samples (Hermite, as the
 * Rust did) from where it started, at its pitch, until its end, with the gain, pitch and pan last set (held, as the
 * engine holds them between ticks, clamped as the engine clamps them), panned at equal power (the Rust's
 * {@code ears} turned back, which is what the client assumes of OpenAL's panning).
 */
final class SimVoices implements Audio.Voices {
	static final class V {
		Bank.Clip clip;
		short[] pcm;
		double pos;
		float gain, pitch = 1.0f, pan, air, send;
		boolean playing = true;
		double startedAt;
	}

	final Map<Long, V> voices = new HashMap<>();
	final Map<String, short[]> pcm = new HashMap<>();
	final List<Double> starts = new ArrayList<>();
	final float rate;
	long ids;
	int stopAlls;
	int maxPlaying;
	/** The next start fails (no channel free). */
	boolean refuse;

	SimVoices(float rate) {
		this.rate = rate;
	}

	@Override
	public long start(Bank.Clip clip, double at) {
		if (refuse) {
			return Audio.NONE;
		}
		V v = new V();
		v.clip = clip;
		v.pcm = pcm.get(clip.name);
		v.pos = at * clip.rate;
		v.startedAt = at;
		starts.add(at);
		voices.put(++ids, v);
		return ids;
	}

	@Override
	public void set(long voice, float gain, float pitch, float pan, float air, float send) {
		V v = voices.get(voice);
		if (v != null) {
			v.gain = Math.clamp(gain, 0.0f, 1.0f);
			v.pitch = Math.clamp(pitch, 0.5f, 2.0f);
			v.pan = pan;
			v.air = air;
			v.send = send;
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
	}

	@Override
	public void stopAll() {
		voices.clear();
		stopAlls++;
	}

	int playingNow() {
		int n = 0;
		for (V v : voices.values()) {
			if (v.playing) {
				n++;
			}
		}
		return n;
	}

	/** Plays {@code left.length} frames into the two ears. */
	void render(float[] left, float[] right) {
		maxPlaying = Math.max(maxPlaying, playingNow());
		for (V v : voices.values()) {
			if (!v.playing || v.pcm == null) {
				continue;
			}
			float angle = (v.pan + 1.0f) * (float) Math.PI * 0.25f;
			float gl = (float) Math.cos(angle) * v.gain, gr = (float) Math.sin(angle) * v.gain;
			double step = v.clip.rate / rate * v.pitch;
			for (int i = 0; i < left.length; i++) {
				if (v.pos >= v.pcm.length - 1) {
					v.playing = false;
					break;
				}
				float s = Sampler.hermite(v.pcm, v.pos);
				left[i] += s * gl;
				right[i] += s * gr;
				v.pos += step;
			}
		}
	}
}
