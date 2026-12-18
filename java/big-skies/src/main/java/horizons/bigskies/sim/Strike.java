package horizons.bigskies.sim;

/**
 * A lightning strike. Ports {@code Strike} of {@code skies/mod/src/sim.rs}.
 *
 * @param at real seconds ({@code Sim.real}) when it struck
 * @param seed the u32 hash it was placed from
 */
public record Strike(double x, double z, double at, int seed) {}
