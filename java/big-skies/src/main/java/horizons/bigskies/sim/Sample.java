package horizons.bigskies.sim;

/**
 * What a system (or the sky as a whole) does above one point. Ports {@code Sample} of {@code skies/mod/src/sim.rs}
 * ({@code Default} is {@code new Sample()}: all zero).
 */
public final class Sample {
	public float cov;
	public float base;
	public float top;
	public float precip;
	public float storm;
	/** Anvil or cirrus coverage, and its height. */
	public float high;
	public float highY;
	/** 0 heaped cumulus .. 1 layered stratus. */
	public float layered;

	public Sample() {}

	public Sample copy() {
		Sample s = new Sample();
		s.cov = cov;
		s.base = base;
		s.top = top;
		s.precip = precip;
		s.storm = storm;
		s.high = high;
		s.highY = highY;
		s.layered = layered;
		return s;
	}
}
