package horizons.bigskies.world;

/** One cell of a land grid (horizon_sdk.rs {@code LandCell}): ground low, mean and high (y), the sea and still water's shares, the air at sea level, wetness, snow line and the arid share. */
public record LandCell(float low, float mean, float high, float sea, float water, float temperature, float wetness,
        float snowLine, float arid) {}
