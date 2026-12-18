package horizons.ranges.headless.checks;

import horizons.ranges.map.Geothermal;
import horizons.ranges.map.World;
import java.util.ArrayList;
import java.util.List;

/**
 * geothermal.rs against Rust: every site and lone hot spring of the covered cells (goldens/geothermal-cells.txt),
 * whole and to the bit (goldens/geothermal-sites.txt; a double may differ in its last bits where it went through
 * atan2, the Dead Sea lake's axis, by 8 ulps), built from Rust's own columns (GeothermalGoldens); and each
 * one's blocks ({@code Geothermal.column} over its square on the probe's made-up ground, hashed:
 * goldens/geothermal-plans.txt). Ports the build half of tests/geothermal.rs (`patches_are_rare_large_and_sound`
 * checks the kinds, sizes and kits; here the sites themselves are Rust's).
 */
public final class GeothermalSitesCheck implements Check {
    @Override
    public String name() {
        return "geothermal sites and blocks";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        World world = World.of(GeothermalGoldens.SEED);
        List<GeothermalGoldens.Cell> cells = GeothermalGoldens.cells();
        List<String> sites = new ArrayList<>(), plans = new ArrayList<>();
        int[] kinds = new int[3];
        GeothermalGoldens.onRust(world, () -> {
            sites.addAll(GeothermalGoldens.sites(world, cells));
            for (GeothermalGoldens.Cell c : cells) {
                Geothermal.Site s = GeothermalGoldens.siteOf(world, c);
                if (s == null) continue;
                if (!c.lone()) kinds[s.kind.ordinal()]++;
                plans.add(GeothermalGoldens.plans(world.seed(), c, s));
            }
            return null;
        });
        boolean ok = GeothermalGoldens.noneMissing(out);
        GeothermalGoldens.nearly = 0;
        boolean sitesOk = GeothermalGoldens.same("geothermal-sites.txt", GeothermalGoldens.lines("geothermal-sites.txt"), sites,
                out, true);
        if (GeothermalGoldens.nearly > 0)
            out.add("  " + GeothermalGoldens.nearly + " site line(s) differ only in a double's last bits (atan2: the lake's axis)");
        boolean plansOk = GeothermalGoldens.same("geothermal-plans.txt", GeothermalGoldens.lines("geothermal-plans.txt"), plans, out);
        out.add(String.format("  %d cells: %d sites (iceland %d, yellowstone %d, dead sea %d) and %d lone springs; sites %s, "
                + "blocks %s", cells.size(), kinds[0] + kinds[1] + kinds[2], kinds[0], kinds[1], kinds[2],
                plans.size() - (kinds[0] + kinds[1] + kinds[2]), sitesOk ? "exact" : "DIFFER", plansOk ? "exact" : "DIFFER"));
        return ok && sitesOk && plansOk;
    }
}
