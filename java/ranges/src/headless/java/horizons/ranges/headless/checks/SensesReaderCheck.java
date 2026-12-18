package horizons.ranges.headless.checks;

import horizons.ranges.api.Cell;
import horizons.ranges.api.Cells;
import horizons.ranges.api.Grid;
import horizons.ranges.api.Hot;
import horizons.ranges.api.MapRanges;
import horizons.ranges.api.Ranges;
import horizons.ranges.api.Senses;
import horizons.ranges.api.Vent;
import horizons.ranges.map.Column;
import horizons.ranges.map.Geothermal;
import horizons.ranges.map.World;
import java.util.List;
import java.util.Optional;

/**
 * The pack's reader (lib.rs, {@link MapRanges}) end to end, headless, as tests/reader.rs asks it: off a Ranges world
 * it answers nothing; started for a seed it answers the senses round the playtest's spawn and Big Skies' floors grid
 * from its own thread, every call returning at once, and the answers are what {@code map.Senses} says there; the
 * geyser watch is the pack's one; {@code readBuilt} runs only on a Ranges world's built map; stopped, it answers
 * nothing again. Reports timings: the senses and a grid on the reader, and geothermal's work per chunk in worldgen.
 *
 * <p>Not yet checked (the landforms area's read-only tile list isn't in this tree: {@code World.readOnly} and
 * {@code builtRound} are stubs): that the reader builds no tile and slows worldgen by no more than noise (reader.rs
 * `the_reader_never_competes_with_worldgen`). Round the spawn every tile read is tile 0 0, built first here.
 */
public final class SensesReaderCheck implements Check {
    static final int[] SPAWN = {48, 112};

    @Override
    public String name() {
        return "senses reader";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        boolean ok = true;
        long seed = GeothermalGoldens.SEED;
        World world = World.of(seed);
        world.home();
        MapRanges api = MapRanges.get();
        MapRanges.stop();
        ok &= check(out, api.senses(48, 112).isEmpty() && api.seed().isEmpty(), "answers off a Ranges world");

        MapRanges.start(seed);
        ok &= check(out, Ranges.api() == api && api.seed().orElse(0) == seed, "installed for the seed");
        // the senses: asked, answered on the reader's thread; no call waits
        long slowest = 0, first = -1, t0 = System.nanoTime();
        Optional<Senses> s = Optional.empty();
        while (s.isEmpty() && System.nanoTime() - t0 < 60_000_000_000L) {
            long c0 = System.nanoTime();
            s = api.senses(SPAWN[0] + 0.5, SPAWN[1] + 0.5);
            if (first < 0) first = System.nanoTime() - c0;
            else slowest = Math.max(slowest, System.nanoTime() - c0);
            if (s.isEmpty()) Thread.sleep(5);
        }
        double answered = (System.nanoTime() - t0) / 1e9;
        ok &= check(out, s.isPresent(), "the senses answered");
        if (s.isPresent()) {
            Senses a = s.get();
            long d0 = System.nanoTime();
            Senses b = horizons.ranges.map.Senses.senses(world, SPAWN[0], SPAWN[1]);
            double direct = (System.nanoTime() - d0) / 1e9;
            d0 = System.nanoTime();
            horizons.ranges.map.Senses.senses(world, SPAWN[0] + 200, SPAWN[1]);
            double warm = (System.nanoTime() - d0) / 1e9;
            boolean same = a.x() == b.x() && a.z() == b.z() && a.ground() == b.ground() && a.water() == b.water()
                    && a.temperature() == b.temperature() && a.wetness() == b.wetness() && a.exposure() == b.exposure()
                    && a.streams().equals(b.streams()) && a.falls().equals(b.falls()) && a.vents().equals(b.vents());
            ok &= check(out, same, "the reader's senses are map.Senses's");
            out.add(String.format("  senses at the spawn: answered after %.2f s; the first call %.3f ms (the reader started, classes loaded), the slowest after it %.3f ms; a read %.3f s "
                    + "(another %.3f s 200 blocks on); %d streams, %d falls, %d vents (nearest %s)", answered, first / 1e6, slowest / 1e6,
                    direct, warm, b.streams().size(), b.falls().size(), b.vents().size(),
                    b.vents().isEmpty() ? "none" : b.vents().get(0).vent() + " at " + (int) b.vents().get(0).x() + " "
                            + (int) b.vents().get(0).z()));
            // moved under 10 blocks: the same answer, no new read
            ok &= check(out, api.senses(SPAWN[0] + 5.5, SPAWN[1] + 0.5).orElse(null) == a, "the same answer within 10 blocks");
        }

        // Big Skies' floors grid round the spawn (reader.rs: 64 cells of 128, a 3 x 3 lattice), within 3 km
        Grid grid = new Grid((int) Math.round((SPAWN[0] - 4096) / 1024.0) * 1024,
                (int) Math.round((SPAWN[1] - 4096) / 1024.0) * 1024, 128, 64, 3, SPAWN[0], SPAWN[1], 3000.0);
        t0 = System.nanoTime();
        Optional<Cells> cells = Optional.empty();
        while ((cells.isEmpty() || !cells.get().grid().equals(grid)) && System.nanoTime() - t0 < 60_000_000_000L) {
            cells = api.cells(7, grid);
            if (cells.isEmpty()) Thread.sleep(5);
        }
        double gridS = (System.nanoTime() - t0) / 1e9;
        ok &= check(out, cells.isPresent(), "the grid answered");
        if (cells.isPresent()) {
            int read = 0, inReach = 0;
            boolean same = true;
            for (int j = 0; j < grid.n(); j++)
                for (int i = 0; i < grid.n(); i++) {
                    Cell c = cells.get().cells().get(j * grid.n() + i);
                    int x = grid.cornerX() + i * grid.size(), z = grid.cornerZ() + j * grid.size();
                    boolean within = Math.hypot(x + 64.0 - grid.centreX(), z + 64.0 - grid.centreZ()) <= grid.reach();
                    inReach += within ? 1 : 0;
                    if (c == null) continue;
                    read++;
                    if (read <= 8) same &= c.equals(horizons.ranges.map.Senses.cell(world, x, z, grid.size(), grid.lattice()));
                }
            ok &= check(out, read == inReach && same, "the grid's cells, those within reach, are map.Senses's");
            out.add(String.format("  floors grid: %d of %d cells (those within 3 km) in %.2f s", read, grid.n() * grid.n(), gridS));
        }

        // the pack's one geyser watch, through the API; readBuilt
        Hot steady = new Hot(1.0f, 70.0f, 1.0f, Vent.GEYSER, 6.0f, 0, true);
        Hot plain = new Hot(1234.6f, 101.0f, -567.2f, Vent.GEYSER, 6.0f, 0, false);
        float g1 = api.geyser((x, y, z, p) -> Optional.empty(), steady, 1.0);
        float g2 = api.geyser((x, y, z, p) -> x == 1234 && y == 97 && z == -568 ? Optional.of("erupting") : Optional.empty(), plain, 10.0);
        float g3 = api.geyser((x, y, z, p) -> x == 1234 && y == 97 && z == -568 ? Optional.of("erupting") : Optional.empty(), plain, 12.0);
        ok &= check(out, g1 == 1.0f && g2 < 0.05f && g3 > 0.99f, "the geyser watch");
        boolean[] ran = {false, false};
        boolean other = api.readBuilt(seed + 1, 0, 0, () -> ran[0] = true);
        boolean own = api.readBuilt(seed, SPAWN[0], SPAWN[1], () -> ran[1] = true);
        ok &= check(out, ran[0] && !other && ran[1] && own, "readBuilt");

        MapRanges.stop();
        ok &= check(out, api.senses(48, 112).isEmpty() && api.cells(7, grid).isEmpty(), "nothing after stop");

        // geothermal's work per chunk in worldgen: the sites near it and every column's plan, round a site
        Geothermal.Site site = Geothermal.site(world, 0, 0);
        if (site != null) {
            int chunks = 0;
            long g0 = System.nanoTime(), blocks = 0;
            for (int cz = -3; cz <= 3; cz++)
                for (int cx = -3; cx <= 3; cx++) {
                    int x0 = ((int) site.x & ~15) + cx * 16, z0 = ((int) site.z & ~15) + cz * 16;
                    List<Geothermal.Site> near = Geothermal.sitesNear(world, x0 + 8, z0 + 8);
                    chunks++;
                    for (int dz = 0; dz < 16; dz++)
                        for (int dx = 0; dx < 16; dx++) {
                            for (Geothermal.Site n : near)
                                if (Geothermal.reach(seed, n, x0 + dx, z0 + dz) < 1.0) {
                                    Column c = world.cachedColumn(x0 + dx, z0 + dz);
                                    blocks += Geothermal.column(seed, n, x0 + dx, z0 + dz, (int) c.ground, false, c.toWater).size();
                                    break;
                                }
                        }
                }
            double per = (System.nanoTime() - g0) / 1e6 / chunks;
            long f0 = System.nanoTime();
            int far = 0;
            for (int k = 0; k < 400; k++) far += Geothermal.sitesNear(world, -3_000 + 16 * k, 1_000).size();
            double farMs = (System.nanoTime() - f0) / 1e6 / 400;
            out.add(String.format("  geothermal per chunk: %.3f ms over a site's %d chunks (%d blocks); %.4f ms a chunk elsewhere "
                    + "from any (sites cached)", per, chunks, blocks, farMs));
        }
        return ok;
    }

    private static boolean check(List<String> out, boolean ok, String what) {
        if (!ok) out.add("  FAILED: " + what);
        return ok;
    }
}
