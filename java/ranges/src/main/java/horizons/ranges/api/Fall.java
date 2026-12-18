package horizons.ranges.api;

/** A waterfall: the middle of its plunge (on the pool's surface at its foot), its drop and its width (blocks). */
public record Fall(float x, float y, float z, float drop, float width) {}
