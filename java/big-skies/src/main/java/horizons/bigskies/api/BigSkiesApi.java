package horizons.bigskies.api;

import java.util.Optional;

/** What Big Skies offers the pack's other mods. Get it with {@link BigSkies#api()}. Any thread; never blocks. */
public interface BigSkiesApi {
    /** The weather where the player is, as Big Skies last had it (empty while it is off, or before it has started). */
    Optional<Weather> weather();
}
