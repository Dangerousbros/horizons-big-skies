package horizons.ranges.api;

/**
 * A stream within earshot: the nearest of its water to the place (x y z: the water's level there), the area it drains
 * (km2: its size), its current (blocks a second) and its width (blocks).
 */
public record Stream(float x, float y, float z, float area, float speed, float width) {}
