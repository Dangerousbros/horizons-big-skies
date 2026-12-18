package horizons.ranges.headless.checks;

import static horizons.ranges.headless.checks.LandformsLines.q;

import horizons.ranges.map.Arch;
import horizons.ranges.map.World;
import java.util.ArrayList;
import java.util.List;

/**
 * The arches against Rust (arch.rs; tests/arches.rs's seeds): for each cell Rust found an arch in (over 16000 blocks,
 * three seeds) and the cell east of it, {@code arch::site}; then {@code solid}, {@code opening} and {@code covers} at
 * 126 points about each arch. Golden: landforms-arches.txt. (Rust's full-square search took 26 s, so the check reads
 * only the cells the golden names.)
 */
public final class LandformsArchesCheck implements Check {
    @Override
    public String name() {
        return "landforms: arches";
    }

    static String arch(Arch a) {
        return a.kind + " " + q(a.centreX) + " " + q(a.centreZ) + " " + q(a.dirX) + " " + q(a.dirZ) + " " + q(a.base) + " "
                + q(a.radius) + " " + q(a.thick) + " " + q(a.breadth) + " " + q(a.rise) + " " + q(a.square) + " "
                + q(a.foot0) + " " + q(a.foot1) + " " + q(a.floor);
    }

    static String probe(Arch a) {
        List<String> vals = new ArrayList<>();
        for (double along : new double[] {-1.2, -1.0, -0.5, 0.0, 0.5, 1.0, 1.2})
            for (double up : new double[] {-0.2, 0.0, 0.3, 0.7, 1.0, 1.3})
                for (double across : new double[] {-0.6, 0.0, 0.6}) {
                    double x = a.centreX + a.dirX * along * a.radius - a.dirZ * across * a.breadth;
                    double z = a.centreZ + a.dirZ * along * a.radius + a.dirX * across * a.breadth;
                    double y = a.base + up * a.radius * a.rise;
                    vals.add(q(a.solid(x, y, z)) + "/" + q(a.opening(x, y, z)) + "/" + (a.covers(x, z) ? 1 : 0));
                }
        return "probe " + String.join(" ", vals);
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        long t0 = System.nanoTime();
        List<String> want = LandformsLines.golden("landforms-arches.txt");
        var t = new LandformsLines.Tally("arches", out);
        int found = 0;
        for (int i = 0; i < want.size(); i++) {
            String w = want.get(i);
            String[] f = w.split(" ");
            long seed = Long.parseLong(f[1]);
            int cx = Integer.parseInt(f[2]), cz = Integer.parseInt(f[3]);
            World world = World.of(seed);
            world.home();
            Arch a = Arch.site(world, cx, cz);
            String head = "cell " + seed + " " + cx + " " + cz + " ";
            t.see(w, head + (a == null ? "-" : arch(a)));
            if (!f[4].equals("-")) {
                i++;
                if (a != null) {
                    found++;
                    t.see(want.get(i), probe(a));
                }
            }
        }
        out.add("  arches: " + found + " arches read");
        return t.done(t0);
    }
}
