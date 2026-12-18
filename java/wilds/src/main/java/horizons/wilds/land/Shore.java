package horizons.wilds.land;

/**
 * The place round the player as Wilds reads it from Ranges' map (a few of senses.rs's fields so far; the Wilds
 * session adds what lib.rs {@code read_land} uses): how exposed it stands, the sea's distance and how much of the coast
 * is cliff, still water near, and the arid country.
 */
public record Shore(float exposure, float toSea, float cliffs, float still, float aridity) {}
