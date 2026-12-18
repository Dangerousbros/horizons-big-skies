package horizons.ranges.api;

/**
 * A square of land summed up, for a weather grid or a fog layer.
 *
 * @param low its lowest ground (absolute y; the sea's floor counts as its surface, 63)
 * @param mean its mean ground
 * @param high its highest ground
 * @param sea the share of it that is sea
 * @param water the share of it that is open water of any kind
 * @param temperature the mean of {@link Senses#temperature()} over it
 * @param wetness the mean of {@link Senses#wetness()} over it
 * @param snowLine its snow line (the lowest)
 * @param arid the share of it in the arid country
 */
public record Cell(float low, float mean, float high, float sea, float water, float temperature, float wetness,
        float snowLine, float arid) {}
