package horizons.bigskies.sim;

/**
 * A strike's thunder on its way to the player. Ports {@code Thunder} of {@code skies/mod/src/sim.rs}.
 *
 * @param due real seconds ({@code Sim.real}) when it is heard
 */
public record Thunder(double due, double x, double z) {}
