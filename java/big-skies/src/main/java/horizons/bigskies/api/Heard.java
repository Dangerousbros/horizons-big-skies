package horizons.bigskies.api;

/**
 * Thunder heard here: how far its strike was (m), how loud it was played (0..1 and more close by), and the weather's
 * real seconds when it was heard ({@link Weather#seconds()} counts the same).
 */
public record Heard(float distance, float loudness, double at) {}
