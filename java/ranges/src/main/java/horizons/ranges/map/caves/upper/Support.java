package horizons.ranges.map.caves.upper;

import horizons.ranges.map.Column;
import horizons.ranges.map.Placed;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.Caves.Look;
import horizons.ranges.map.caves.upper.Upper.Mat;
import horizons.ranges.map.caves.upper.Upper.Span;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Port of continents/caves/upper/support.rs: nothing of the tier's that falls is left over a hole (James: "No floating
 * sand or gravel: everything that falls needs support"). The desert caves' sand, the sinkholes' and halls' rubble (its
 * gravel): at decoration, on the finished blocks (vanilla's carvers and caves come after the tier's fill and may open
 * under them), each such block left standing over air, water or lava is set in stone: sand to sandstone, red sand to
 * red sandstone, gravel to andesite. From the lowest up, so a block over one set rests on it.
 */
public final class Support {
    private Support() {}

    /** What a block that falls is set as; null for one that doesn't fall. */
    private static String set(String name) {
        int b = name.indexOf('[');
        String n = b < 0 ? name : name.substring(0, b);
        return switch (n) {
            case "minecraft:sand" -> "minecraft:sandstone";
            case "minecraft:red_sand" -> "minecraft:red_sandstone";
            case "minecraft:gravel" -> "minecraft:andesite";
            default -> null;
        };
    }

    private static boolean falls(Mat m) {
        return m.is("minecraft:sand") || m.is("minecraft:red_sand") || m.is("minecraft:gravel") || m.equals(Mat.RUBBLE) || m.equals(Mat.POOL_BED);
    }

    public static void decorate(World world, int x0, int z0, Look look, List<Placed> plan) {
        Desert.Near dn = Desert.near(world, x0, z0);
        Karst.Near kn = Karst.near(world, x0, z0);
        Halls.Near hn = Halls.near(world, x0, z0);
        long seed = world.seed();
        List<Span> spans = new ArrayList<>();
        for (int dz = 0; dz < 16; dz++) {
            for (int dx = 0; dx < 16; dx++) {
                int x = x0 + dx, z = z0 + dz;
                Column c = Caves.column(world, x, z);
                spans.clear();
                Desert.column(world, dn, x, z, c, spans);
                Karst.column(world, kn, x, z, c, spans);
                Halls.column(world, hn, x, z, c, spans);
                // (y, block): sorted by y then block, deduplicated by y (the first kept), as Rust's sort_unstable and
                // dedup_by_key
                List<long[]> ys = new ArrayList<>();
                List<String> tos = new ArrayList<>();
                for (Span s : spans) {
                    if (!falls(s.mat())) continue;
                    for (int y = s.lo(); y < s.hi(); y++) {
                        String to = set(s.mat().block(seed, x, y, z));
                        if (to != null) {
                            ys.add(new long[] {y, tos.size()});
                            tos.add(to);
                        }
                    }
                }
                if (ys.isEmpty()) continue;
                long[][] arr = ys.toArray(new long[0][]);
                Arrays.sort(arr, (a, b) -> {
                    int k = Long.compare(a[0], b[0]);
                    return k != 0 ? k : tos.get((int) a[1]).compareTo(tos.get((int) b[1]));
                });
                List<Integer> setAt = new ArrayList<>();
                int last = Integer.MIN_VALUE;
                boolean first = true;
                for (long[] p : arr) {
                    int y = (int) p[0];
                    if (!first && y == last) continue;
                    first = false;
                    last = y;
                    String to = tos.get((int) p[1]);
                    if (look.at(x, y, z) != Cell.SOLID || setAt.contains(y - 1)) continue;
                    Cell under = look.at(x, y - 1, z);
                    if (under == Cell.AIR || under == Cell.WATER || under == Cell.LAVA) {
                        plan.add(new Placed(x, y, z, to));
                        setAt.add(y);
                    }
                }
            }
        }
    }
}
