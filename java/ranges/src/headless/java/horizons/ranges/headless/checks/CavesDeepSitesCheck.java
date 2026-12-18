package horizons.ranges.headless.checks;

import java.util.List;

/**
 * caves/deep against Rust: the site of every probed cell (river or rift: type, box, every 2nd column's puts hashed) or why it has none (goldens/caves-deep-sites.txt, from java/ranges/rust-probe/caves-deep built with
 * {@code --features full}). The run is shared with the other CavesDeep*Check classes ({@link CavesDeepParity}).
 */
public final class CavesDeepSitesCheck implements Check {
    @Override
    public String name() {
        return "caves deep sites";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        CavesDeepParity p = CavesDeepParity.get();
        boolean ok = CavesDeepParity.same("caves-deep-sites.txt", p.sites, out);
        out.add(String.format("  Java: site choice %.2f ms a cell cold, %.2f warm", p.siteMs, p.siteWarmMs));
        return ok;
    }
}
