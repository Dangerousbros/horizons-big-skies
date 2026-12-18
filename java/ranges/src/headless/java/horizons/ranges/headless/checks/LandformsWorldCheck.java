package horizons.ranges.headless.checks;

import static horizons.ranges.headless.checks.LandformsLines.SEED;
import static horizons.ranges.headless.checks.LandformsLines.q;

import horizons.ranges.map.Column;
import horizons.ranges.map.Landform;
import horizons.ranges.map.Ops;
import horizons.ranges.map.World;
import java.util.ArrayList;
import java.util.List;

/**
 * The rest of mod.rs and landform.rs's helpers against Rust: {@code watershed} (/ranges river) at eight columns;
 * {@code plain_at}, {@code crag}, {@code volcanic}, {@code river_near}, {@code mouth_near} and {@code spring_near} at
 * 400 random points; {@code mushroom_isles} within 7000 blocks. Golden: landforms-misc.txt. Then the reading thread
 * (mod.rs's read-only list; tests/reader.rs): a thread reading only builds no tile, reads what worldgen built exactly
 * as worldgen does, and counts a miss for a tile not built.
 */
public final class LandformsWorldCheck implements Check {
    @Override
    public String name() {
        return "landforms: watershed, river / mouth / spring near, mushroom isles, reading only";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        World world = World.of(SEED);
        world.home();
        long t0 = System.nanoTime();
        List<String> want = LandformsLines.golden("landforms-misc.txt");
        var t = new LandformsLines.Tally("world helpers", out);
        int i = 0;
        for (; want.get(i).startsWith("watershed "); i++) {
            String[] f = want.get(i).split(" ", 4);
            int x = Integer.parseInt(f[1]), z = Integer.parseInt(f[2]);
            t.see(want.get(i), "watershed " + x + " " + z + " " + world.watershed(x, z));
        }
        Ops.Rng r = new Ops.Rng(11);
        double[] rn = new double[2], mo = new double[5], sp = new double[3];
        for (int n = 0; n < 400; n++, i++) {
            double x = r.uniform(-6000.0, 6000.0), z = r.uniform(-6000.0, 6000.0);
            double crag = Landform.crag(world.seed(), x, z, r.uniform(0.0, 1.0), r.uniform(0.0, 20.0), r.uniform(0.1, 1.0));
            String river = Landform.riverNear(world, x, z, 48.0, rn) ? q(rn[0]) + ":" + q(rn[1]) : "-";
            String mouth = Landform.mouthNear(world, x, z, 300.0, mo)
                    ? q(mo[0]) + ":" + q(mo[1]) + ":" + q(mo[2]) + ":" + q(mo[3]) + ":" + q(mo[4]) : "-";
            String spring = Landform.springNear(world, x, z, 200.0, sp) ? q(sp[0]) + ":" + q(sp[1]) + ":" + q(sp[2]) : "-";
            boolean volcanic = Landform.volcanic(world.seed(), x, z, r.uniform(-0.6, 0.2));
            t.see(want.get(i), "point " + q(x) + " " + q(z) + " " + q(world.plainAt(x, z)) + " " + q(crag) + " "
                    + (volcanic ? 1 : 0) + " " + river + " " + mouth + " " + spring);
        }
        List<double[]> m = new ArrayList<>(world.mushroomIsles(0.0, 0.0, 7000.0));
        m.sort((a, b) -> a[0] != b[0] ? Double.compare(a[0], b[0]) : Double.compare(a[1], b[1]));
        List<String> ms = new ArrayList<>();
        for (double[] p : m) ms.add(q(p[0]) + ":" + q(p[1]));
        t.see(want.get(i), "mushroom_isles " + String.join(" ", ms));
        boolean ok = t.done(t0);

        // reading only: on a thread of its own, what worldgen built read exactly as worldgen reads it, and nothing more
        t0 = System.nanoTime();
        World fresh = world;
        // (worldgen's side: every tile within READ_MARGIN of the columns read built first)
        double[] home = fresh.home();
        double half = horizons.ranges.map.Tile.SIZE / 2.0, size = horizons.ranges.map.Tile.SIZE, r0 = World.READ_MARGIN + 400.0;
        for (int k = 0; k < 16; k++)
            for (double dz : new double[] {-r0, r0})
                for (double dx : new double[] {-r0, r0}) {
                    double[] mp = {k * 37 + home[0], -k * 53 + home[1]};
                    fresh.tile((int) Math.floor((mp[0] + dx + half) / size), (int) Math.floor((mp[1] + dz + half) / size));
                }
        Column[] mine = new Column[16];
        for (int k = 0; k < 16; k++) mine[k] = fresh.column(k * 37, -k * 53);
        String[] result = new String[1];
        Thread reader = new Thread(() -> {
            StringBuilder sb = new StringBuilder();
            World.readOnly();
            boolean same = true;
            for (int k = 0; k < 16; k++) {
                int x = k * 37, z = -k * 53;
                Column[] got = new Column[1];
                boolean clean = fresh.readIfBuilt(x, z, () -> got[0] = fresh.column(x, z));
                if (!clean || got[0] == null || !LandformsLines.col(x, z, got[0]).equals(LandformsLines.col(x, z, mine[k])))
                    same = false;
            }
            int before = fresh.tilesBuilt();
            long missed = World.misses();
            Column far = fresh.column(900_000, 900_000);
            long nowMissed = World.misses();
            boolean far0 = !fresh.builtRound(900_000, 900_000, 0.0);
            sb.append(same ? "built ground read as worldgen reads it" : "built ground read DIFFERENTLY");
            sb.append(nowMissed > missed && fresh.tilesBuilt() == before && far0 && far != null
                    ? "; unbuilt ground missed, nothing built" : "; unbuilt ground NOT handled");
            result[0] = sb.toString();
        });
        reader.start();
        reader.join();
        boolean readOk = result[0] != null && !result[0].contains("DIFFER") && !result[0].contains("NOT");
        out.add(String.format("reading only: %s (%.1f s)", result[0], (System.nanoTime() - t0) / 1e9));
        return ok && readOk;
    }
}
