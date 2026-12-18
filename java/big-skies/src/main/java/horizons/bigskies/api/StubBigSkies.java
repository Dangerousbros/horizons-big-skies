package horizons.bigskies.api;

import java.util.Optional;

/** The stand-in until the sky is ported: as Big Skies switched off (no weather published). */
public final class StubBigSkies implements BigSkiesApi {
    @Override
    public Optional<Weather> weather() {
        return Optional.empty();
    }
}
