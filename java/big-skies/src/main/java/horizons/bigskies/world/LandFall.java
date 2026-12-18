package horizons.bigskies.world;

/** A waterfall the map knows of (horizon_sdk.rs {@code LandFall}): its plunge point on the pool's surface, drop and width. */
public record LandFall(float x, float y, float z, float drop, float width) {}
