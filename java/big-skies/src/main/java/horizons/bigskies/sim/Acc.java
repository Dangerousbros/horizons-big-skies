package horizons.bigskies.sim;

/**
 * Systems over one place, combined: coverage as a union, cloud base and layering weighted by coverage, the tallest
 * top, the highest anvil. Ports {@code Acc} of {@code skies/mod/src/sim.rs} ({@code Default} is {@code new Acc()}).
 */
public final class Acc {
	private float clear;
	private float wsum;
	private float base;
	private float layered;
	private float top;
	private float precip;
	private float storm;
	private float highClear;
	private float highY;
	private boolean any;

	public void add(Sample s) {
		if (!any) {
			any = true;
			clear = 1.0f;
			highClear = 1.0f;
		}
		clear *= 1.0f - RustMath.clamp(s.cov, 0.0f, 1.0f);
		if (s.high > 0.0f) {
			highClear *= 1.0f - RustMath.clamp(s.high, 0.0f, 1.0f);
			highY = RustMath.max(highY, s.highY);
		}
		if (s.cov > 0.0f) {
			wsum += s.cov;
			base += s.base * s.cov;
			layered += s.layered * s.cov;
			float t = s.base + (s.top - s.base) * RustMath.min(s.cov * 2.5f, 1.0f);
			top = RustMath.max(top, t);
		}
		precip = RustMath.max(precip, s.precip);
		storm = RustMath.max(storm, s.storm);
	}

	public Sample finish() {
		Sample s = new Sample();
		if (!any) {
			s.base = 1200.0f;
			s.top = 1200.0f;
			s.highY = 8000.0f;
			return s;
		}
		float b;
		float l;
		if (wsum > 0.0f) {
			b = base / wsum;
			l = layered / wsum;
		} else {
			b = 1200.0f;
			l = 0.0f;
		}
		s.cov = 1.0f - clear;
		s.base = b;
		s.top = RustMath.max(top, b);
		s.precip = precip;
		s.storm = storm;
		s.high = 1.0f - highClear;
		s.highY = highY > 0.0f ? highY : 8000.0f;
		s.layered = l;
		return s;
	}
}
