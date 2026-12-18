package horizons.bigskies.api;

import java.util.Objects;

/** Where the pack finds Big Skies' {@link BigSkiesApi}. Until the sky runs, the stub answers (no weather). */
public final class BigSkies {
    private static volatile BigSkiesApi api = new StubBigSkies();

    private BigSkies() {}

    public static BigSkiesApi api() {
        return api;
    }

    /** For Big Skies itself: put the sky's own in place of the stub. */
    public static void install(BigSkiesApi impl) {
        api = Objects.requireNonNull(impl);
    }
}
