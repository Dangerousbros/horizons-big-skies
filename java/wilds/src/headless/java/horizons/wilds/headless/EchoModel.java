package horizons.wilds.headless;

import horizons.wilds.audio.Synth;

/**
 * The Rust's echo (synth.rs {@code Reverb}: a pre-delay, then for each ear eight damped combs side by side and four
 * all-passes, Freeverb's shape), as a model for the checks: on Java the engine's EFX reverb plays the echo
 * ({@code Echo}), and the soundscape's checks hear this in its place. The room is set as the soundscape hands it to
 * the engine (its size in steps), so the Rust's crossing of two sets of combs is left out.
 */
final class EchoModel {
	private static final class Comb {
		final float[] line;
		int at;
		float damp;

		Comb(float longest, float rate) {
			line = new float[(int) (longest * rate) + 2];
		}

		float run(float x, float len, float feedback, float dark) {
			int n = line.length;
			float back = at + n - len;
			int i = (int) back;
			float f = back - i;
			int i0 = i % n, i1 = (i + 1) % n;
			float out = line[i0] * (1.0f - f) + line[i1] * f;
			damp = out * (1.0f - dark) + damp * dark;
			line[at] = x + damp * feedback;
			if (++at == n) {
				at = 0;
			}
			return out;
		}
	}

	private static final class Allpass {
		final float[] line;
		int at;

		Allpass(float seconds, float rate) {
			line = new float[(int) (seconds * rate) + 1];
		}

		float run(float x) {
			float delayed = line[at];
			float out = delayed - 0.5f * x;
			line[at] = x + 0.5f * delayed;
			if (++at == line.length) {
				at = 0;
			}
			return out;
		}
	}

	private static final class Side {
		final Comb[] combs = new Comb[8];
		final Allpass[] passes = new Allpass[4];
		final float[] lens = new float[8];

		Side(float rate, float spread) {
			float[] ap = {12.6f, 10.0f, 7.7f, 5.1f};
			for (int i = 0; i < 8; i++) {
				float ms = Synth.COMBS_MS[i] + spread;
				combs[i] = new Comb(ms * Synth.SCALE_MAX / 1000.0f, rate);
				lens[i] = ms / 1000.0f * rate;
			}
			for (int i = 0; i < 4; i++) {
				passes[i] = new Allpass((ap[i] + spread * 0.3f) / 1000.0f, rate);
			}
		}

		float run(float x, float scale, float[] feedback, float dark) {
			float sum = 0.0f;
			for (int i = 0; i < 8; i++) {
				sum += combs[i].run(x, lens[i] * scale, feedback[i], dark);
			}
			float out = sum * 0.125f;
			for (Allpass p : passes) {
				out = p.run(out);
			}
			return out;
		}
	}

	final float rate;
	private final float[] pre;
	private int at;
	private final Side[] sides;
	float scale = 1.0f, ring = 0.5f, dark = 0.28f, preSeconds;
	private final float[] feedback = new float[8];

	EchoModel(float rate) {
		this.rate = rate;
		pre = new float[(int) (Synth.PRE_MAX * rate) + 2];
		sides = new Side[]{new Side(rate, 0.0f), new Side(rate, 0.9f)};
		feedbacks();
	}

	void room(float scale, float ring, float dark, float pre) {
		this.scale = Math.min(scale, Synth.SCALE_MAX);
		this.ring = ring;
		this.dark = dark;
		this.preSeconds = Math.min(pre, Synth.PRE_MAX);
		feedbacks();
	}

	/** Each comb's feedback for the tail to fall 60 dB in {@code ring} seconds, at its length. */
	private void feedbacks() {
		float r = Math.max(ring, 0.05f);
		for (int i = 0; i < 8; i++) {
			float seconds = sides[0].lens[i] * scale / rate;
			feedback[i] = Math.min((float) Math.pow(10.0, -3.0 * seconds / r), 0.97f);
		}
	}

	/** One frame: the echo of {@code input} for each ear, into {@code out}. */
	void run(float input, float[] out) {
		int n = pre.length;
		pre[at] = input;
		float back = at + n - preSeconds * rate;
		int i = (int) back;
		float f = back - i;
		float x = pre[i % n] * (1.0f - f) + pre[(i + 1) % n] * f;
		if (++at == n) {
			at = 0;
		}
		out[0] = sides[0].run(x, scale, feedback, dark);
		out[1] = sides[1].run(x, scale, feedback, dark);
	}
}
