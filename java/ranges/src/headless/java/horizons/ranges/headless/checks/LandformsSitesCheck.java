package horizons.ranges.headless.checks;

import static horizons.ranges.headless.checks.LandformsLines.SEED;
import static horizons.ranges.headless.checks.LandformsLines.q;

import horizons.ranges.map.Column;
import horizons.ranges.map.Landform;
import horizons.ranges.map.World;
import java.util.List;

/**
 * The landform sites against Rust (landform.rs; tests/landforms.rs's ground): every site over a 4000-block square, the
 * full column at and round each, with {@code cover} and {@code scatter} there, and every undercut (hollow) over a
 * 6000-block square read every 16 blocks. Goldens: landforms-sites.txt, landforms-columns.txt, landforms-hollows.txt.
 */
public final class LandformsSitesCheck implements Check {
    @Override
    public String name() {
        return "landforms: sites, site columns, hollows";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        World world = World.of(SEED);
        world.home();
        boolean ok = true;

        long t0 = System.nanoTime();
        List<String> want = LandformsLines.golden("landforms-sites.txt");
        List<Landform.Site> sites = Landform.sites(world, -2000.0, -2000.0, 2000.0, 2000.0);
        var t = new LandformsLines.Tally("landform sites", out);
        if (sites.size() != want.size()) {
            out.add("  landform sites: " + sites.size() + " in Java, " + want.size() + " in Rust");
            t.bad++;
        }
        for (int i = 0; i < Math.min(sites.size(), want.size()); i++) t.see(want.get(i), LandformsLines.site(sites.get(i)));
        ok &= t.done(t0);

        t0 = System.nanoTime();
        want = LandformsLines.golden("landforms-columns.txt");
        t = new LandformsLines.Tally("site columns", out);
        int n = 0;
        for (Landform.Site s : sites) {
            double r = 0.7 * s.r();
            double[][] offs = {{0.0, 0.0}, {r, 0.0}, {-r, 0.0}, {0.0, r}, {0.0, -r}};
            for (double[] d : offs) {
                double mx = s.x() + d[0], mz = s.z() + d[1];
                int[] xz = LandformsLines.worldCol(world, mx, mz);
                Column c = world.column(xz[0], xz[1]);
                String got = LandformsLines.col(xz[0], xz[1], c) + " | " + q(mx) + " " + q(mz) + " "
                        + LandformsLines.qn(Landform.cover(world, mx, mz, c.ground)) + " " + q(Landform.scatter(world, mx, mz));
                if (n < want.size()) t.see(want.get(n), got);
                n++;
            }
        }
        if (n != want.size()) t.bad++;
        ok &= t.done(t0);

        t0 = System.nanoTime();
        want = LandformsLines.golden("landforms-hollows.txt");
        t = new LandformsLines.Tally("hollows", out);
        int all = 0, hollows = 0, k = 0;
        Column c = new Column();
        for (int z = -3000; z < 3000; z += 16)
            for (int x = -3000; x < 3000; x += 16) {
                world.column(x, z, c);
                all++;
                if (c.hollowLo < c.hollowHi) {
                    hollows++;
                    String got = LandformsLines.col(x, z, c);
                    t.see(k < want.size() ? want.get(k) : "(none)", got);
                    k++;
                }
            }
        t.see(want.get(want.size() - 1), "hollows " + hollows + " of " + all);
        ok &= t.done(t0);
        return ok;
    }
}
