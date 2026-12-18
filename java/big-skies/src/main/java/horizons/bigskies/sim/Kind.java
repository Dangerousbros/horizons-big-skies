package horizons.bigskies.sim;

/**
 * The kinds of weather system. Ports {@code Kind} of {@code skies/mod/src/sim.rs}; the ordinal is Rust's {@code as u8}.
 * Rust's {@code name()} is {@link #label()} here (a Java enum's {@code name()} is its constant's name).
 */
public enum Kind {
	/** A field of fair-weather cumulus. */
	FAIR,
	/** A cumulus congestus that rains for a while. */
	SHOWER,
	/** A cumulonimbus: a tower to ten kilometres with an anvil, a rain core, lightning. */
	STORM,
	/** A long band of nimbostratus and steady rain, lying across the wind, with cirrus running ahead. */
	FRONT,
	/** A grey deck of stratocumulus: an overcast sky. */
	DECK;

	/** Rust's {@code KINDS}, in order. */
	public static final Kind[] KINDS = values();

	public static Kind fromU8(int v) {
		return switch (v & 0xff) {
			case 1 -> SHOWER;
			case 2 -> STORM;
			case 3 -> FRONT;
			case 4 -> DECK;
			default -> FAIR;
		};
	}

	public String label() {
		return switch (this) {
			case FAIR -> "fair-weather cumulus";
			case SHOWER -> "shower";
			case STORM -> "thunderstorm";
			case FRONT -> "rain front";
			case DECK -> "overcast deck";
		};
	}
}
