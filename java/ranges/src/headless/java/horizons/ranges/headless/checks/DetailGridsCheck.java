package horizons.ranges.headless.checks;

import static horizons.ranges.headless.checks.DetailParity.FNV0;
import static horizons.ranges.headless.checks.DetailParity.fnvD;
import static horizons.ranges.headless.checks.DetailParity.fnvI;
import static horizons.ranges.headless.checks.DetailParity.fnvL;
import static horizons.ranges.headless.checks.DetailParity.fnvS;

import horizons.ranges.map.Boulders;
import horizons.ranges.map.Column;
import horizons.ranges.map.Ecology;
import horizons.ranges.map.Glaciers;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
import horizons.ranges.map.Rivers;
import horizons.ranges.map.Scree;
import horizons.ranges.map.Shores;
import horizons.ranges.map.Summits;
import horizons.ranges.map.World;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The detail modules' own public functions against Rust over their areas (the probe's `grids`,
 * {@code goldens/detail-grids.txt}): glaciers' ice, valley, lakes and in_lake; summits' height and top; scree's cones;
 * rivers' site and jams; shores' palms, pools and sea rocks; boulders' near, span, block and carpet. And the Rust test
 * coasts.rs palms_only_in_the_warm's first part, over the palm square: every palm in the warm class or over, and some.
 */
public final class DetailGridsCheck implements Check {
    @Override
    public String name() {
        return "detail grids";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        World world = World.of(DetailParity.SEED);
        Map<String, int[]> chunks = new HashMap<>();
        for (String l : DetailParity.lines("detail-plan.txt")) {
            String[] f = l.split(" ");
            chunks.put(f[0], new int[] {Integer.parseInt(f[1]), Integer.parseInt(f[2])});
        }
        List<String> got = new ArrayList<>();
        // glaciers
        int[] c = chunks.get("glacier");
        long h = FNV0;
        for (int z = c[1] - 24; z < c[1] + 40; z += 2)
            for (int x = c[0] - 24; x < c[0] + 40; x += 2) {
                Glaciers.Ice ice = Glaciers.ice(world, x, z);
                // (quantised: through perlin's sin and cos)
                h = fnvI(fnvI(fnvI(h, q(ice.t())), ice.valley() ? 1 : 0), q(Glaciers.valley(world, x, z)));
            }
        got.add(String.format("glaciers.ice %016x", h));
        c = chunks.get("lake");
        h = FNV0;
        List<Glaciers.Lake> lakes = Glaciers.lakesNear(world, c[0] - 32, c[1] - 32, c[0] + 48, c[1] + 48);
        for (Glaciers.Lake l : lakes) h = fnvI(fnvL(fnvD(fnvD(fnvD(h, l.x()), l.z()), l.r()), 0), l.level());
        for (int z = c[1] - 16; z < c[1] + 32; z++)
            for (int x = c[0] - 16; x < c[0] + 32; x++) h = fnvI(h, Glaciers.inLake(world, x, z) ? 1 : 0);
        got.add(String.format("glaciers.lakes %d %016x", lakes.size(), h));
        // summits
        c = chunks.get("summit");
        h = FNV0;
        for (int z = c[1] - 24; z < c[1] + 40; z++)
            for (int x = c[0] - 24; x < c[0] + 40; x++) {
                Column col = world.cachedColumn(x, z);
                h = fnvD(fnvD(h, Summits.height(world, x, z)), Summits.top(world, x, z, col));
            }
        got.add(String.format("summits.height %016x", h));
        // scree
        c = chunks.get("scree");
        List<double[]> cones = Scree.conesIn(world, c[0] - 128, c[1] - 128, c[0] + 128, c[1] + 128);
        h = FNV0;
        for (double[] k : cones) for (double v : k) h = fnvD(h, v);
        got.add(String.format("scree.cones %d %016x", cones.size(), h));
        // rivers
        c = chunks.get("river");
        h = FNV0;
        int n = 0;
        for (int z = c[1] - 40; z < c[1] + 56; z++)
            for (int x = c[0] - 40; x < c[0] + 56; x++) {
                String s = Rivers.site(world, x, z);
                if (s != null) n++;
                h = fnvS(h, s == null ? "-" : s);
            }
        got.add(String.format("rivers.site %d %016x", n, h));
        c = chunks.get("jam");
        int ci = Math.floorDiv(c[0], 96), cj = Math.floorDiv(c[1], 96);
        List<int[]> jams = Rivers.jamsIn(world, ci - 2, cj - 2, ci + 3, cj + 3);
        h = FNV0;
        for (int[] j : jams) h = fnvI(fnvI(h, j[0]), j[1]);
        got.add(String.format("rivers.jams %d %016x", jams.size(), h));
        // shores: palms (and coasts.rs: every palm warm), pools, rocks
        c = chunks.get("palm");
        h = FNV0;
        n = 0;
        int cold = 0;
        for (int z = c[1] - 100; z < c[1] + 100; z++)
            for (int x = c[0] - 100; x < c[0] + 100; x++) {
                int[] foot = Shores.palmFoot(world, x, z);
                if (foot[0] != x || foot[1] != z) continue;
                List<Placed> v = Shores.palm(world, x, z);
                if (v == null) continue;
                n++;
                if (Ecology.klass(world.cachedColumn(x, z)) < 3) cold++;
                for (Placed p : v) h = fnvS(fnvI(fnvI(fnvI(h, p.x()), p.y()), p.z()), p.block());
            }
        got.add(String.format("shores.palm %d %016x", n, h));
        boolean warm = n > 0 && cold == 0;
        out.add(String.format("  detail: %d palms on the warm coast, %d under the warm class (coasts.rs palms_only_in_the_warm)", n, cold));
        String[][] kinds = {{"pool", "6"}, {"stack", "36"}, {"iceberg", "36"}};
        for (String[] k : kinds) {
            c = chunks.get(k[0]);
            int cell = Integer.parseInt(k[1]);
            int i0 = Math.floorDiv(c[0], cell) - 6, j0 = Math.floorDiv(c[1], cell) - 6;
            h = FNV0;
            n = 0;
            for (int j = j0; j < j0 + 13; j++)
                for (int i = i0; i < i0 + 13; i++) {
                    if (k[0].equals("pool")) {
                        Shores.Pool p = Shores.poolAt(world, i, j);
                        if (p == null) continue;
                        n++;
                        h = fnvI(fnvD(fnvD(fnvD(fnvI(fnvI(fnvI(h, p.x()), p.z()), p.level()), p.a()), p.b()), p.turn()), p.deep());
                    } else {
                        Shores.SeaRock r = Shores.rockAt(world, i, j);
                        if (r == null) continue;
                        n++;
                        h = fnvI(fnvD(fnvD(fnvD(fnvS(fnvI(fnvI(h, r.x()), r.z()), rustName(r.kind())), r.a()), r.b()), r.turn()), r.high());
                    }
                }
            got.add(String.format("shores.%s %d %016x", k[0], n, h));
        }
        // boulders
        c = chunks.get("boulders");
        int bx = c[0], bz = c[1];
        List<Boulders.Boulder> bs = Boulders.near(world, bx - 56, bz - 56, bx + 71, bz + 71);
        h = FNV0;
        for (Boulders.Boulder b : bs) {
            for (double v : new double[] {b.x, b.z, b.base, b.cy, b.r[0], b.r[1], b.r[2], b.dir[0], b.dir[1], b.moss}) h = fnvD(h, v);
            h = fnvS(fnvS(fnvL(fnvI(h, b.erratic ? 1 : 0), b.seed), b.rock), b.weathered);
        }
        for (int z = bz - 56; z < bz + 72; z++)
            for (int x = bx - 56; x < bx + 72; x++) {
                double fx = x + 0.5, fz = z + 0.5;
                for (Boulders.Boulder b : bs) {
                    double[] s = b.span(fx, fz);
                    if (s == null) continue;
                    // (quantised: through perlin's sin and cos)
                    h = fnvI(fnvI(h, (int) Ops.round(s[0] * 1024.0)), (int) Ops.round(s[1] * 1024.0));
                    h = fnvS(h, b.block(x, (int) s[1], z, true));
                    h = fnvI(h, b.carpet(x, z) ? 1 : 0);
                }
            }
        got.add(String.format("boulders.near %d %016x", bs.size(), h));

        List<String> want = DetailParity.lines("detail-grids.txt");
        int ok = 0;
        for (int i = 0; i < Math.max(want.size(), got.size()); i++) {
            String g = i < got.size() ? got.get(i) : "(none)", w = i < want.size() ? want.get(i) : "(none)";
            if (g.equals(w)) ok++;
            else out.add("  detail grid " + g + ", Rust " + w);
        }
        out.add(String.format("detail grids: %d/%d match Rust", ok, want.size()));
        return ok == want.size() && got.size() == want.size() && warm;
    }

    static int q(double v) {
        return (int) Ops.round(v * 1024.0);
    }

    /** Rust's Debug name of a sea rock's kind. */
    static String rustName(Shores.Rock k) {
        return switch (k) {
            case STACK -> "Stack";
            case ARCH -> "Arch";
            case SKERRY -> "Skerry";
            case ICEBERG -> "Iceberg";
            case ISLET -> "Islet";
        };
    }
}
