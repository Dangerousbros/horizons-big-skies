package horizons.bigskies.sim;

/**
 * Rust's float and integer semantics where Java's differ, for the port of {@code skies/mod/src/sim.rs} and
 * {@code noise.rs}: {@code f32::max}/{@code min} ignore a NaN (Java's {@link Math#max} returns it), {@code clamp}
 * lets a NaN through, {@code as u32} of a negative float is 0, {@code f32::round} rounds halves away from zero (Java's
 * {@link Math#round} rounds them up), and {@code rem_euclid} is never negative.
 *
 * <p>Trigonometry: Java has no f32 sine, cosine or arc tangent, so the f32 ones here round {@link StrictMath}'s double
 * result once to float (the correctly rounded value but for a vanishing few arguments), and sim.rs's f64 ones are
 * {@link StrictMath}'s (fdlibm). Rust calls the C library's instead: on Windows the CRT's {@code sinf} and {@code cosf}
 * are a unit off in the last place for about 6 arguments in 10,000, and its {@code sin} and {@code cos} now and then
 * differ from fdlibm's by a unit. The Rust probe that makes the parity golden ({@code java/big-skies/rust-probe}) pins
 * those calls to fdlibm (and the f32 ones to fdlibm rounded to float), so the check is exact for everything else; with
 * the CRT's own, the weather differs from this port only in the last bits of positions and drifts, never in a count,
 * kind, seed, regime or random draw (see the probe's README).
 */
final class RustMath {
	private RustMath() {}

	static float max(float a, float b) {
		if (Float.isNaN(a)) {
			return b;
		}
		if (Float.isNaN(b)) {
			return a;
		}
		return a > b ? a : b;
	}

	static float min(float a, float b) {
		if (Float.isNaN(a)) {
			return b;
		}
		if (Float.isNaN(b)) {
			return a;
		}
		return a < b ? a : b;
	}

	static double max(double a, double b) {
		if (Double.isNaN(a)) {
			return b;
		}
		if (Double.isNaN(b)) {
			return a;
		}
		return a > b ? a : b;
	}

	static double min(double a, double b) {
		if (Double.isNaN(a)) {
			return b;
		}
		if (Double.isNaN(b)) {
			return a;
		}
		return a < b ? a : b;
	}

	/** Rust's {@code f32::clamp}: a NaN stays NaN. */
	static float clamp(float x, float lo, float hi) {
		if (x < lo) {
			x = lo;
		}
		if (x > hi) {
			x = hi;
		}
		return x;
	}

	static double clamp(double x, double lo, double hi) {
		if (x < lo) {
			x = lo;
		}
		if (x > hi) {
			x = hi;
		}
		return x;
	}

	static float sin(float x) {
		return (float) StrictMath.sin(x);
	}

	static float cos(float x) {
		return (float) StrictMath.cos(x);
	}

	static float atan2(float y, float x) {
		return (float) StrictMath.atan2(y, x);
	}

	static float sqrt(float x) {
		// (the double square root rounded to float is the correctly rounded float square root, as Rust's sqrtf)
		return (float) Math.sqrt(x);
	}

	static float floor(float x) {
		return (float) Math.floor(x);
	}

	/** Rust's {@code f32 as u32}: saturating, NaN and negatives to 0. */
	static int asU32(float v) {
		if (!(v > 0.0f)) {
			return 0;
		}
		if (v >= 4294967296.0f) {
			return -1;
		}
		return (int) (long) v;
	}

	/** Rust's {@code f64 as u32}. */
	static int asU32(double v) {
		if (!(v > 0.0)) {
			return 0;
		}
		if (v >= 4294967296.0) {
			return -1;
		}
		return (int) (long) v;
	}

	/** Rust's {@code f64 as usize}, as a long (saturating, NaN and negatives to 0). */
	static long asUsize(double v) {
		return v > 0.0 ? (long) v : 0L;
	}

	/** Rust's {@code f32::round}: halves away from zero. */
	static float round(float x) {
		double r = Math.floor(Math.abs((double) x) + 0.5);
		return (float) Math.copySign(r, x);
	}

	/** Rust's {@code f64::rem_euclid}. */
	static double remEuclid(double a, double b) {
		double r = a % b;
		return r < 0.0 ? r + Math.abs(b) : r;
	}
}
