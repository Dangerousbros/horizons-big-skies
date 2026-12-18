package horizons.ranges.headless.checks;

import java.util.List;

/**
 * caves/deep against Rust: every 48th column over the regions' and the sites' patches, and every 6th point of each river's course: the region and band, the planned blocks, the channel and current, the volumes near, the sense (goldens/caves-deep-points.txt, from java/ranges/rust-probe/caves-deep built with
 * {@code --features full}). The run is shared with the other CavesDeep*Check classes ({@link CavesDeepParity}).
 */
public final class CavesDeepPointsCheck implements Check {
    @Override
    public String name() {
        return "caves deep points";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        CavesDeepParity p = CavesDeepParity.get();
        boolean ok = CavesDeepParity.same("caves-deep-points.txt", p.points, out);
        out.add(String.format("  Java: points %.0f ms", p.pointsMs));
        return ok;
    }
}
