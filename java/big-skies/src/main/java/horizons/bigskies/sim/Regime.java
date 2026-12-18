package horizons.bigskies.sim;

/**
 * A day's character. Ports {@code Regime} of {@code skies/mod/src/sim.rs}; Rust's {@code name()} is {@link #label()}
 * here (a Java enum's {@code name()} is its constant's name), and {@code REGIMES} is {@link #REGIMES}.
 */
public enum Regime {
	CLEAR,
	FAIR,
	SHOWERY,
	THUNDERY,
	OVERCAST,
	RAINY;

	public static final Regime[] REGIMES = values();

	public String label() {
		return switch (this) {
			case CLEAR -> "clear";
			case FAIR -> "fair";
			case SHOWERY -> "showery";
			case THUNDERY -> "thundery";
			case OVERCAST -> "overcast";
			case RAINY -> "rainy";
		};
	}

	/** The regime named {@code s}, or null. */
	public static Regime parse(String s) {
		for (Regime r : REGIMES) {
			if (r.label().equals(s)) {
				return r;
			}
		}
		return null;
	}

	public int index() {
		return ordinal();
	}

	/**
	 * What tomorrow is likely to be, as weights over REGIMES: weather keeps to its course for a while, fronts bring
	 * rain, rain clears to showers, settled spells build to thunder. (Clear spells are short and showers common: a
	 * world's sky should rarely be empty, and rain should come by often enough to be met. Thunder stays special.)
	 */
	int[] next() {
		return switch (this) {
			case CLEAR -> new int[] {25, 40, 15, 5, 8, 7};
			case FAIR -> new int[] {10, 33, 24, 13, 8, 12};
			case SHOWERY -> new int[] {8, 27, 30, 10, 9, 16};
			case THUNDERY -> new int[] {6, 25, 30, 17, 6, 16};
			case OVERCAST -> new int[] {4, 12, 14, 4, 30, 36};
			case RAINY -> new int[] {4, 10, 40, 5, 14, 27};
		};
	}

	/** How many systems of each kind (KINDS order) the sky round the player holds on such a day. */
	float[] targets() {
		return switch (this) {
			// (a clear day still has a few fair-weather cumulus on the horizon)
			case CLEAR -> new float[] {6.0f, 0.0f, 0.0f, 0.0f, 0.0f};
			// (and a fair one the odd shower in the distance)
			case FAIR -> new float[] {14.0f, 3.0f, 0.0f, 0.0f, 0.0f};
			case SHOWERY -> new float[] {10.0f, 11.0f, 1.0f, 0.0f, 0.0f};
			case THUNDERY -> new float[] {8.0f, 5.0f, 5.0f, 0.0f, 0.0f};
			case OVERCAST -> new float[] {3.0f, 0.0f, 0.0f, 0.0f, 3.0f};
			case RAINY -> new float[] {2.0f, 3.0f, 0.0f, 3.0f, 2.0f};
		};
	}

	/** The thin scattered cloud everywhere: {coverage, how high cumulus bases sit} (dry air lifts them). */
	float[] background() {
		return switch (this) {
			case CLEAR -> new float[] {0.05f, 1500.0f};
			case FAIR -> new float[] {0.14f, 1150.0f};
			case SHOWERY -> new float[] {0.18f, 900.0f};
			case THUNDERY -> new float[] {0.12f, 1000.0f};
			case OVERCAST -> new float[] {0.3f, 700.0f};
			case RAINY -> new float[] {0.3f, 600.0f};
		};
	}

	/**
	 * Where the wind comes from (degrees: 0 east, 90 south, 180 west, 270 north) and how hard it blows (m/s) on such a
	 * day, as {from, speed}. Fronts come in on south-westerlies; behind them the wind veers north-westerly; settled
	 * days are light westerlies.
	 */
	float[] wind() {
		return switch (this) {
			case CLEAR -> new float[] {180.0f, 4.0f};
			case FAIR -> new float[] {190.0f, 5.0f};
			case SHOWERY -> new float[] {225.0f, 8.0f};
			case THUNDERY -> new float[] {200.0f, 6.0f};
			case OVERCAST -> new float[] {160.0f, 5.0f};
			case RAINY -> new float[] {135.0f, 10.0f};
		};
	}

	/** How the day's air mass moves the freezing level (blocks): warm and humid before thunder, cold behind fronts. */
	float freezeShift() {
		return switch (this) {
			case CLEAR -> 0.0f;
			case FAIR -> 10.0f;
			case SHOWERY -> -25.0f;
			case THUNDERY -> 35.0f;
			case OVERCAST -> -10.0f;
			case RAINY -> -20.0f;
		};
	}

	/** The chance of valley fog the next morning. */
	public float fogChance() {
		return switch (this) {
			case CLEAR -> 0.6f;
			case FAIR -> 0.45f;
			case SHOWERY -> 0.35f;
			case THUNDERY -> 0.35f;
			case OVERCAST -> 0.15f;
			case RAINY -> 0.5f;
		};
	}
}
