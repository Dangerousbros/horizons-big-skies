package horizons.ranges.headless.checks;

import horizons.ranges.map.Geothermal;
import horizons.ranges.map.World;
import java.util.ArrayList;
import java.util.List;

/**
 * geothermal.rs's and senses.rs's questions about a place against Rust (goldens/geothermal-places.txt): round each
 * covered site, on a 3-block lattice out to 30 blocks past 1.4 of its radius, {@code at}, {@code reach},
 * {@code edge}, {@code treeKept} (the treeline of tests/geothermal.rs `treeline_ramps_up`) and each pool's
 * {@code poolOut}, hashed (the distances quantised to 1/1024: they pass through hypot and the noise's sin and cos);
 * and senses.rs {@code vents_near} from beside each site (tests/senses.rs
 * `vents_falls_and_streams_are_found`), every field but a steam vent's y (the full column's ground, with the
 * landforms). On Rust's own columns (GeothermalGoldens).
 */
public final class GeothermalPlacesCheck implements Check {
    @Override
    public String name() {
        return "geothermal places and vents";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        World world = World.of(GeothermalGoldens.SEED);
        List<GeothermalGoldens.Cell> cells = GeothermalGoldens.cells();
        List<String> got = new ArrayList<>();
        GeothermalGoldens.onRust(world, () -> {
            for (GeothermalGoldens.Cell c : cells) {
                Geothermal.Site s = GeothermalGoldens.siteOf(world, c);
                if (s != null) got.addAll(GeothermalGoldens.places(world, c, s));
            }
            return null;
        });
        boolean ok = GeothermalGoldens.noneMissing(out);
        List<String> want = GeothermalGoldens.lines("geothermal-places.txt");
        boolean same = GeothermalGoldens.same("geothermal-places.txt", want, got, out);
        long vents = got.stream().filter(l -> l.startsWith("vent ")).count();
        out.add(String.format("  %d sites' places and %d vents: %s", got.size() - vents, vents, same ? "exact" : "DIFFER"));
        return ok && same;
    }
}
