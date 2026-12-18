package horizons.wilds.audio;

/**
 * Where to put a voice for the game's sound engine so each ear gets what the Rust's mix gave it.
 *
 * <p>The Rust panned each sound itself at equal power ({@link Sampler#ears}: {@code cos a} to the left ear, {@code sin a}
 * to the right, {@code a} a quarter turn across the pan). On Java a voice is a mono source placed round the listener,
 * and OpenAL Soft pans it by its own law, which is not that: straight ahead it gives each ear 0.596 of the sound (the
 * Rust 0.707, so 1.5 dB less in all), and from 60 degrees round it is in one ear only. Measured on the OpenAL Soft the
 * game ships (1.25.2, through its loopback device with the game's context: HRTF off, the output limiter on;
 * {@code LoudnessCheck}), every 3 degrees from ahead to the right: {@link #RIGHT}, {@link #LEFT}.
 *
 * <p>{@link #engine} turns a pan into the angle whose two ears stand in the Rust's ratio, and the gain that brings
 * their sum back to the Rust's power. A voice then sounds in each ear as it did on Horizon.
 */
public final class Panning {
	/** Degrees between the measured angles. */
	static final float STEP = 3.0f;
	/** The right ear's share of a source this many steps right of ahead (0 to 60 degrees). */
	static final float[] RIGHT = {0.5956f, 0.6346f, 0.6727f, 0.7097f, 0.7455f, 0.7797f, 0.8122f, 0.8428f, 0.8713f, 0.8974f,
			0.9212f, 0.9423f, 0.9607f, 0.9763f, 0.9889f, 0.9985f, 1.0051f, 1.0085f, 1.0088f, 1.0059f, 1.0000f};
	/** The left ear's share of the same source. */
	static final float[] LEFT = {0.5956f, 0.5561f, 0.5163f, 0.4763f, 0.4365f, 0.3970f, 0.3582f, 0.3203f, 0.2835f, 0.2480f,
			0.2141f, 0.1819f, 0.1517f, 0.1237f, 0.0979f, 0.0747f, 0.0540f, 0.0361f, 0.0211f, 0.0090f, 0.0000f};

	private Panning() {
	}

	/** A voice for the engine: where it is ({@code angle}, radians right of ahead) and what its gain is multiplied by. */
	public record Placed(double angle, float gain) {
	}

	/**
	 * The engine's angle and gain for a voice the Rust would have played at {@code pan} (-1 the left ear only .. 1 the
	 * right only, {@link Sampler#pan}): its ears then get {@code cos a} and {@code sin a} of it, as the Rust's.
	 */
	public static Placed engine(float pan) {
		float p = Math.clamp(pan, -1.0f, 1.0f);
		double a = (Math.abs(p) + 1.0) * Math.PI / 4;
		// (the far ear over the near one the Rust wanted, 1 ahead to 0 at the side)
		// (at most 1: straight ahead cos/sin rounds a hair over it, past the table's first ratio, and was missed)
		double want = Math.min(Math.cos(a) / Math.sin(a), 1.0);
		int last = RIGHT.length - 1;
		float steps = last;
		for (int i = 0; i < last; i++) {
			double r0 = LEFT[i] / RIGHT[i], r1 = LEFT[i + 1] / RIGHT[i + 1];
			if (want <= r0 && want >= r1) {
				steps = i + (float) ((r0 - want) / Math.max(r0 - r1, 1e-9));
				break;
			}
		}
		int i = Math.min((int) steps, last - 1);
		float t = steps - i;
		float near = RIGHT[i] + (RIGHT[i + 1] - RIGHT[i]) * t;
		float far = LEFT[i] + (LEFT[i + 1] - LEFT[i]) * t;
		float gain = (float) (1.0 / Math.sqrt(near * near + far * far));
		double angle = Math.toRadians(steps * STEP) * Math.signum(p);
		return new Placed(angle, gain);
	}
}
