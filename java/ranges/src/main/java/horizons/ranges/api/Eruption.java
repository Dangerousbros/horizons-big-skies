package horizons.ranges.api;

/**
 * A geyser's eruption as the game's own block was seen playing it (seconds of the world's clock, its game time / 20):
 * when it began, and when it ended ({@link Double#NaN} while it plays).
 */
public record Eruption(double began, double ended) {}
