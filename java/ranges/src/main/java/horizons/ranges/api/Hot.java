package horizons.ranges.api;

/**
 * One vent: where (its middle, the ground or water there), what, and how big (blocks across).
 *
 * @param site the site's kind: 0 Yellowstone, 1 Iceland, 2 the Dead Sea (its rim is salt)
 * @param steady a geyser that plays all the time (lava under it), not now and then
 */
public record Hot(float x, float y, float z, Vent vent, float size, int site, boolean steady) {}
