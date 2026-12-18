package horizons.bigskies.sim;

/**
 * The forms a storm takes. Ports {@code StormForm} of {@code skies/mod/src/sim.rs}; Rust's {@code name()} is
 * {@link #label()} here.
 */
public enum StormForm {
	/** One great tower. */
	CELL,
	/** Several towers in a knot, at different stages. */
	CLUSTER,
	/** A squall line across the wind. */
	LINE,
	/** A small, tall lone storm. */
	PULSE;

	public String label() {
		return switch (this) {
			case CELL -> "thunderstorm";
			case CLUSTER -> "cluster of thunderstorms";
			case LINE -> "squall line";
			case PULSE -> "lone thunderstorm";
		};
	}
}
