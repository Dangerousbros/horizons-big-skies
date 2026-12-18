package horizons.bigskies.sim;

/**
 * A climate cell's land (from the pack's terrain mod, land.rs): its mean and highest ground (y), its snow line (y),
 * its share of arid country. Ports {@code Land} of {@code skies/mod/src/sim.rs}.
 */
public record Land(float mean, float high, float snowLine, float arid) {}
