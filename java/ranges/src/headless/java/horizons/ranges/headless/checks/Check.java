package horizons.ranges.headless.checks;

import java.util.List;

/**
 * One area's parity check against Rust, run by {@code gradlew :ranges:mapCheck} (MapCheck finds every class in this
 * package that implements it, so each area adds its own file and no shared list is edited). A check reads its Rust
 * goldens from {@code src/headless/resources/goldens/} (on the classpath as {@code /goldens/...}); how each golden was
 * made from the Rust tree is in {@code java/ranges/rust-probe/}.
 */
public interface Check {
    /** Short name, for the report. */
    String name();

    /** Runs the check, adding report lines to {@code out}; true if it passed. */
    boolean run(List<String> out) throws Exception;
}
