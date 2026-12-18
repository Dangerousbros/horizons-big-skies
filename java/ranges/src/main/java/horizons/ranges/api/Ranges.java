package horizons.ranges.api;

import java.util.Objects;

/**
 * Where the pack finds Ranges' {@link RangesApi}. Until Ranges installs its reader, the stub answers (nothing known,
 * everywhere), so a caller never needs to check for null.
 */
public final class Ranges {
    private static volatile RangesApi api = new StubRanges();

    private Ranges() {}

    /** The API in use now. */
    public static RangesApi api() {
        return api;
    }

    /** For Ranges itself: put its reader in place of the stub. */
    public static void install(RangesApi impl) {
        api = Objects.requireNonNull(impl);
    }
}
