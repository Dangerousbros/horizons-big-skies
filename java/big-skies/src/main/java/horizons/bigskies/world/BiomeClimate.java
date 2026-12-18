package horizons.bigskies.world;

import java.util.List;

/**
 * A climate read's answer (horizon_sdk.rs {@code BiomeClimate}): the biomes met, each one's temperature and downfall,
 * and the biome of each column asked as an index into them (null: none, or Ranges' map not built there yet).
 */
public record BiomeClimate(int tag, List<String> biomes, float[] temperatures, float[] downfalls, Integer[] columns) {}
