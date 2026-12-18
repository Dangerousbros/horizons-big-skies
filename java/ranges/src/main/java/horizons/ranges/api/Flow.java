package horizons.ranges.api;

import java.util.List;
import java.util.Optional;

/**
 * The streams' water round a place on a lattice {@link #STEP} blocks apart, {@link #N} a side (its north-west point at
 * {@code corner}, x z): each point's current at the surface (blocks a second, x and z) and how rough the water runs
 * there (0 to 1: the steeper its surface falls downstream and the faster it runs, the rougher), or null off a stream's
 * water (the sea and still water are none). {@code points} is row by row, north to south, each {@code float[3]} or
 * null.
 */
public record Flow(int[] corner, List<float[]> points) {
    /** The lattice's spacing (blocks) and points a side (Rust FLOW_STEP, FLOW_N). */
    public static final int STEP = 4, N = 21;

    /** The point nearest x z: its current and roughness, if it is on a stream's water. */
    public Optional<float[]> at(double x, double z) {
        // (Rust's f64::round: half away from zero)
        double i = roundHalfAway((x - corner[0]) / STEP), j = roundHalfAway((z - corner[1]) / STEP);
        if (i < 0 || i >= N || j < 0 || j >= N) return Optional.empty();
        int k = (int) j * N + (int) i;
        return k < points.size() ? Optional.ofNullable(points.get(k)) : Optional.empty();
    }

    private static double roundHalfAway(double v) {
        return Math.copySign(Math.floor(Math.abs(v) + 0.5), v);
    }
}
