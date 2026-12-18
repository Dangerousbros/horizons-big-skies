package horizons.ranges.headless.checks;

import horizons.ranges.map.Detail;
import horizons.ranges.map.Placed;
import horizons.ranges.map.World;
import java.util.List;

/**
 * The small-scale detail against Rust: {@code Detail.plan} for the probe's chunks (glaciers, a proglacial lake,
 * summits, scree, forest floors, rivers' bars, riffles, margin ice and log jams, palms, sea ice, reefs, kelp, rock
 * pools, sea rocks, boulders and an erratic, a geothermal site, a cave entrance, dune grass, shafts everywhere), with the probe's made-up `look`, each chunk's block
 * count and FNV-1a 64 against {@code goldens/detail-plan.txt} (java/ranges/rust-probe/detail). The columns are the
 * Java World's and the other areas' functions the real ports, landforms on as in the Rust.
 */
public final class DetailPlanCheck implements Check {
    @Override
    public String name() {
        return "detail plan";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        World world = World.of(DetailParity.SEED);
        int ok = 0, n = 0;
        long blocks = 0, nanos = 0;
        for (String line : DetailParity.lines("detail-plan.txt")) {
            String[] f = line.split(" ");
            int x0 = Integer.parseInt(f[1]), z0 = Integer.parseInt(f[2]);
            long t0 = System.nanoTime();
            List<Placed> plan = Detail.plan(world, x0, z0, (x, y, z) -> DetailParity.fake(world, x, y, z));
            nanos += System.nanoTime() - t0;
            String got = plan.size() + " " + String.format("%016x", DetailParity.planHash(plan));
            String want = f[3] + " " + f[4];
            n++;
            blocks += plan.size();
            if (got.equals(want)) ok++;
            else out.add(String.format("  detail plan %s %d %d: %s, Rust %s", f[0], x0, z0, got, want));
        }
        out.add(String.format("detail plan: %d/%d chunks match Rust (%d blocks, %.1f ms a chunk with the tiles' first builds)", ok, n,
                blocks, nanos / 1e6 / n));
        out.add("  " + warm(world, 3));
        return ok == n;
    }

    /**
     * Warm time a chunk, as the probe's {@code time ROUNDS}: the golden's chunks again (the tiles built, the caches
     * warm), then each round the same chunks 640 blocks further east each time (fresh columns).
     */
    static String warm(World world, int rounds) throws Exception {
        List<int[]> chunks = new java.util.ArrayList<>();
        for (String line : DetailParity.lines("detail-plan.txt")) {
            String[] f = line.split(" ");
            chunks.add(new int[] {Integer.parseInt(f[1]), Integer.parseInt(f[2])});
        }
        for (int[] c : chunks) Detail.plan(world, c[0], c[1], (x, y, z) -> DetailParity.fake(world, x, y, z));
        long t0 = System.nanoTime(), blocks = 0;
        for (int r = 0; r < rounds; r++)
            for (int[] c : chunks)
                blocks += Detail.plan(world, c[0] + 16 * 40 * (r + 1), c[1], (x, y, z) -> DetailParity.fake(world, x, y, z)).size();
        double ms = (System.nanoTime() - t0) / 1e6 / (rounds * chunks.size());
        return String.format("detail plan warm: %.3f ms a chunk over %d chunks (%d blocks; the probe's `time %d`)", ms,
                rounds * chunks.size(), blocks, rounds);
    }
}
