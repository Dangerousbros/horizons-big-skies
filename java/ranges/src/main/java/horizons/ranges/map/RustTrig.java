package horizons.ranges.map;

/**
 * The detail's sin and cos as the Rust original gets them on Windows (the MSVC runtime's), for the angles where Java's
 * differ in the last bit. The detail walks rings at fixed angles (k π/4, k τ/12, τ k/8) and rounds radius × cos or sin
 * to a column, or keeps the direction (a scree cone's fall line); there both answers must be the Rust's bit for bit.
 * Measured with the detail probe (java/ranges/rust-probe/detail) over every such angle: cos agrees with {@link Math#cos}
 * at all of them, sin with {@link Math#sin} at all but π/4 and 8 τ/12, which are recorded here. At other angles
 * (a palm's lean, a boulder's turn) neither Math nor StrictMath matches the runtime everywhere: about 3 in 100 angles
 * differ in the last bit either way, so these fall back to Math, the closer one (and much the closer for pow).
 */
public final class RustTrig {
    private RustTrig() {}

    /** π/4 (as Rust's FRAC_PI_4 and k × FRAC_PI_4, τ × k / 8 at k = 1) and 8 × τ / 12, and their sines. */
    private static final long QUARTER = 0x3fe921fb54442d18L, EIGHT_TWELFTHS = 0x4010c152382d7365L;
    private static final double SIN_QUARTER = Double.longBitsToDouble(0x3fe6a09e667f3bcdL),
            SIN_EIGHT_TWELFTHS = Double.longBitsToDouble(0xbfebb67ae8584ca9L);

    public static double sin(double a) {
        long b = Double.doubleToRawLongBits(a);
        if (b == QUARTER) return SIN_QUARTER;
        if (b == EIGHT_TWELFTHS) return SIN_EIGHT_TWELFTHS;
        return Math.sin(a);
    }

    public static double cos(double a) {
        return Math.cos(a);
    }
}
