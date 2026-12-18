package horizons.ranges.headless.checks;

import java.util.List;

/**
 * caves/deep against Rust: the region of every probed cell (style, middle, radius) and its heart (shape, lake, bounds, every 3rd column's puts hashed, dark share) (goldens/caves-deep-regions.txt, from java/ranges/rust-probe/caves-deep built with
 * {@code --features full}). The run is shared with the other CavesDeep*Check classes ({@link CavesDeepParity}).
 */
public final class CavesDeepRegionsCheck implements Check {
    @Override
    public String name() {
        return "caves deep regions";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        CavesDeepParity p = CavesDeepParity.get();
        boolean ok = CavesDeepParity.same("caves-deep-regions.txt", p.regions, out);
        out.add(String.format("  Java: region choice %.2f ms a cell (cold, with the hearts), hearts' columns and dark shares %.0f ms", p.regionMs, p.heartsMs));
        return ok;
    }
}
