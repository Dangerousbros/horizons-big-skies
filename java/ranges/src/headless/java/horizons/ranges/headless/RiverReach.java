package horizons.ranges.headless;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ecology;
import horizons.ranges.map.Geothermal;
import horizons.ranges.map.Locate;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.deep.Deep;
import horizons.ranges.map.caves.deep.Reach;
import horizons.ranges.map.caves.deep.River;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;

/**
 * The underground rivers' reach and the salt lakes' rarity at a seed, from the map alone (no game): how many rivers,
 * passages and sinkholes lie in a square round a point, the share of land within 500 and 1,000 blocks of a way to a
 * river (a passage's top chamber above y 0, or a sinkhole), the nearest
 * river {@code /ranges locate} finds, and the salt lakes (Dead Sea sites with their lake) and arid land in the square.
 * {@code gradlew :ranges:riverReach -PreachArgs="seed x z half"} (not part of check).
 */
public final class RiverReach {
    private RiverReach() {}

    public static void main(String[] args) {
        long seed = Long.parseLong(args[0]);
        int ox = args.length > 1 ? Integer.parseInt(args[1]) : 0, oz = args.length > 2 ? Integer.parseInt(args[2]) : 0;
        int half = args.length > 3 ? Integer.parseInt(args[3]) : 5000;
        World world = World.of(seed);
        world.home();
        if (args.length > 4 && args[4].equals("inspect")) {
            // the rivers whose boxes reach within half of x z: levels, sinkhole, passages, every 10th course point
            for (Deep s : Deep.sitesIn(world, ox - half, oz - half, ox + half, oz + half)) {
                if (!(s.plan instanceof River r)) continue;
                int[] lv = r.levels();
                double[][] pts = r.points();
                System.out.printf(Locale.ROOT, "river from %.0f %.0f, %d points, levels %d..%d, box %s %s%n", pts[0][0], pts[0][1], pts.length,
                        lv[0], lv[lv.length - 1], Arrays.toString(s.min), Arrays.toString(s.max));
                double[] sink = Reach.sink(r);
                if (sink != null) System.out.printf(Locale.ROOT, "  sinkhole %.1f %.1f ground %.0f radius %.1f bottom %.0f%n", sink[0], sink[1], sink[2], sink[3], sink[4]);
                for (int[] t : Reach.passageTops(r)) System.out.println("  passage top " + t[0] + " " + t[1] + " " + t[2]);
                for (int k = 0; k < pts.length; k += 10) {
                    int kk = Math.min(k + 1, pts.length - 1);
                    System.out.printf(Locale.ROOT, "  point %d: %.0f %.0f level %d, heading %.0f%n", k, pts[k][0], pts[k][1], lv[k],
                            Math.toDegrees(Math.atan2(-(pts[kk][0] - pts[k][0]), pts[kk][1] - pts[k][1])));
                }
            }
            return;
        }
        long t0 = System.nanoTime();
        int x0 = ox - half, z0 = oz - half, x1 = ox + half, z1 = oz + half;
        int pad = 1100;
        List<double[]> ways = new ArrayList<>();
        int rivers = 0, passages = 0, sinks = 0, high = 0;
        double riverLen = 0;
        int[] levels = new int[2];
        levels[0] = Integer.MAX_VALUE;
        levels[1] = Integer.MIN_VALUE;
        for (Deep s : Deep.sitesIn(world, x0 - pad, z0 - pad, x1 + pad, z1 + pad)) {
            if (!(s.plan instanceof River r)) continue;
            double[][] pts = r.points();
            boolean in = pts[0][0] >= x0 && pts[0][0] <= x1 && pts[0][1] >= z0 && pts[0][1] <= z1;
            int[] lv = r.levels();
            if (in) {
                rivers++;
                riverLen += pts.length * 4.0;
                levels[0] = Math.min(levels[0], lv[lv.length - 1]);
                levels[1] = Math.max(levels[1], lv[0]);
                if (lv[0] > 0) high++;
            }
            double[] sink = Reach.sink(r);
            if (sink != null) {
                ways.add(new double[] {sink[0], sink[1]});
                if (in) sinks++;
            }
            for (int[] t : Reach.passageTops(r)) {
                if (t[1] < 0) continue;
                ways.add(new double[] {t[0], t[2]});
                if (in) passages++;
            }
        }
        // the land on a 50-block lattice
        int land = 0, w500 = 0, w1000 = 0, arid = 0;
        double[] near = new double[(2 * half / 50 + 1) * (2 * half / 50 + 1)];
        int nn = 0;
        // ways by 500-block bucket
        java.util.HashMap<Long, List<double[]>> grid = new java.util.HashMap<>();
        for (double[] w : ways)
            grid.computeIfAbsent(key((int) Math.floor(w[0] / 500), (int) Math.floor(w[1] / 500)), k -> new ArrayList<>()).add(w);
        for (int z = z0; z <= z1; z += 50)
            for (int x = x0; x <= x1; x += 50) {
                Column c = world.cachedColumn(x, z);
                if (c.ground < Ecology.SEA || c.toSea <= 0.0f) continue;
                land++;
                if (Ecology.arid(c)) arid++;
                double best = Double.MAX_VALUE;
                int bx = Math.floorDiv(x, 500), bz = Math.floorDiv(z, 500);
                for (int dz = -3; dz <= 3; dz++)
                    for (int dx = -3; dx <= 3; dx++) {
                        List<double[]> l = grid.get(key(bx + dx, bz + dz));
                        if (l == null) continue;
                        for (double[] w : l) best = Math.min(best, Math.hypot(w[0] - x, w[1] - z));
                    }
                near[nn++] = best;
                if (best <= 500) w500++;
                if (best <= 1000) w1000++;
            }
        double[] sorted = Arrays.copyOf(near, nn);
        Arrays.sort(sorted);
        double km2 = land * 50.0 * 50.0 / 1e6;
        System.out.printf(Locale.ROOT, "seed %d, square %d km round %d %d: land %.1f km2 (%d points), arid %.1f km2%n", seed,
                2 * half / 1000, ox, oz, km2, land, arid * 2500.0 / 1e6);
        System.out.printf(Locale.ROOT, "  rivers %d (%.2f per km2 of land, %.1f km), %d above y 0, levels %d..%d; passages up %d, sinkholes %d%n",
                rivers, rivers / km2, riverLen / 1000, high, levels[0], levels[1], passages, sinks);
        System.out.printf(Locale.ROOT, "  land within 500 of a way: %.1f%%, within 1000: %.1f%%, median %.0f, 90th %.0f%n",
                100.0 * w500 / land, 100.0 * w1000 / land, sorted[nn / 2], sorted[(int) (nn * 0.9)]);
        Locate.Found f = Locate.find(world, Locate.Kind.RIVER, ox, oz, Locate.RADIUS);
        System.out.println("  locate river from " + ox + " " + oz + ": "
                + (f == null ? "none" : f.x() + " " + f.y() + " " + f.z() + " (" + Math.round(f.distance()) + "): " + f.what()));
        // salt lakes: the geothermal cells
        int sites = 0, salt = 0;
        List<String> lakes = new ArrayList<>();
        for (int cz = Math.floorDiv(z0, Geothermal.CELL); cz <= Math.floorDiv(z1, Geothermal.CELL); cz++)
            for (int cx = Math.floorDiv(x0, Geothermal.CELL); cx <= Math.floorDiv(x1, Geothermal.CELL); cx++) {
                Geothermal.Site s = Geothermal.site(world, cx, cz);
                if (s == null) continue;
                sites++;
                if (s.pools.stream().anyMatch(p -> p.form() == Geothermal.Form.LAKE)) {
                    salt++;
                    lakes.add((int) s.x + " " + (int) s.z);
                }
            }
        System.out.printf(Locale.ROOT, "  geothermal sites %d, salt lakes %d %s%n", sites, salt, lakes);
        Locate.Found sl = Locate.find(world, Locate.Kind.SALT_LAKE, ox, oz, Locate.RADIUS);
        System.out.println("  locate salt_lake: " + (sl == null ? "none" : sl.x() + " " + sl.z() + " (" + Math.round(sl.distance()) + ")"));
        System.out.printf(Locale.ROOT, "  %.1f s%n", (System.nanoTime() - t0) / 1e9);
    }

    private static long key(int a, int b) {
        return (long) a << 32 | (b & 0xFFFF_FFFFL);
    }
}
