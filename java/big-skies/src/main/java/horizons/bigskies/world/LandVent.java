package horizons.bigskies.world;

/**
 * A geothermal vent (horizon_sdk.rs {@code LandVent}): {@code kind} 0 a hot spring, 1 a geyser, 2 a steam vent, 3 a
 * lava fissure; {@code site} 0 Yellowstone, 1 Iceland, 2 the Dead Sea; its size across (blocks), and how hard it plays
 * now (0..1: a geyser erupting).
 */
public record LandVent(float x, float y, float z, int kind, int site, float size, float strength) {}
