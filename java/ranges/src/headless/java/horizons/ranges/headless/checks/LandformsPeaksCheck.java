package horizons.ranges.headless.checks;

import static horizons.ranges.headless.checks.LandformsLines.SEED;

import horizons.ranges.map.Column;
import horizons.ranges.map.Geothermal;
import horizons.ranges.map.Peaks;
import horizons.ranges.map.World;
import java.util.ArrayList;
import java.util.List;

/**
 * The peaks against Rust (peaks.rs): {@code near} and {@code volcanoes_in_cell} at the peaks within 7000 blocks of the
 * map's origin and at random points; the full column (with {@code crater_column}) over each peak at 57 points from its
 * summit out past its foot; and the geothermal sites of the 49 cells round the origin (the part of geothermal.rs the
 * volcanoes' siting reads, ported in the geothermal stub). Golden: landforms-peaks.txt.
 */
public final class LandformsPeaksCheck implements Check {
    @Override
    public String name() {
        return "landforms: peaks";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        World world = World.of(SEED);
        world.home();
        long t0 = System.nanoTime();
        List<String> want = LandformsLines.golden("landforms-peaks.txt");
        var t = new LandformsLines.Tally("peaks", out);
        int all = Integer.parseInt(want.get(0).substring(4));
        int i = 1;
        List<Peaks.Peak> peaks = new ArrayList<>();
        for (; i < want.size() && want.get(i).startsWith("near "); i++) {
            String w = want.get(i);
            String[] f = w.split(" ", 4);
            double px = Double.longBitsToDouble(Long.parseUnsignedLong(f[1], 16));
            double pz = Double.longBitsToDouble(Long.parseUnsignedLong(f[2], 16));
            List<String> near = new ArrayList<>(), cell = new ArrayList<>();
            List<Peaks.Peak> got = Peaks.near(world, px, pz);
            for (Peaks.Peak p : got) near.add(LandformsLines.peak(p));
            for (Peaks.Peak p : Peaks.volcanoesInCell(world, px, pz)) cell.add(LandformsLines.peak(p));
            t.see(w, "near " + f[1] + " " + f[2] + " " + LandformsLines.q(px) + " " + LandformsLines.q(pz) + " "
                    + String.join(" ; ", near) + " | " + String.join(" ; ", cell));
            // (the first `all` points are the peaks themselves: each one's own is the one at its summit)
            if (i <= all)
                for (Peaks.Peak p : got)
                    if (p.x() == px && p.z() == pz) {
                        peaks.add(p);
                        break;
                    }
        }
        if (peaks.size() != all) {
            out.add("  peaks: found " + peaks.size() + " of the " + all + " peaks at their summits");
            t.bad++;
        }
        for (Peaks.Peak p : peaks) {
            List<double[]> pts = new ArrayList<>();
            pts.add(new double[] {p.x(), p.z()});
            for (double f : new double[] {0.05, 0.1, 0.2, 0.4, 0.6, 0.85, 1.05})
                for (int k = 0; k < 8; k++) {
                    double a = 2.0 * Math.PI * k / 8.0 + 0.3;
                    double rr = f * Math.max(p.reach(), p.ridge());
                    pts.add(new double[] {p.x() + rr * Math.cos(a), p.z() + rr * Math.sin(a)});
                }
            for (double[] m : pts) {
                int[] xz = LandformsLines.worldCol(world, m[0], m[1]);
                Column c = world.column(xz[0], xz[1]);
                Peaks.CraterColumn cc = Peaks.craterColumn(world, xz[0], xz[1]);
                String crater = cc == null ? "-"
                        : cc.floor() + " " + (cc.lavaTop() == null ? "-" : cc.lavaTop().toString()) + " " + cc.top() + " "
                                + cc.under() + " " + cc.clearTo();
                t.see(i < want.size() ? want.get(i) : "(none)", LandformsLines.col(xz[0], xz[1], c) + " | " + crater);
                i++;
            }
        }
        for (int j = -3; j <= 3; j++)
            for (int k = -3; k <= 3; k++) {
                Geothermal.Site s = Geothermal.site(world, k, j);
                String got = "geothermal " + k + " " + j + " " + (s == null ? "-"
                        : LandformsLines.q(s.x) + " " + LandformsLines.q(s.z) + " " + LandformsLines.q(s.r) + " "
                                + s.kind.name().replace(' ', '_'));
                t.see(i < want.size() ? want.get(i) : "(none)", got);
                i++;
            }
        if (i != want.size()) {
            out.add("  peaks: " + (want.size() - i) + " golden lines left unread");
            t.bad++;
        }
        return t.done(t0);
    }
}
