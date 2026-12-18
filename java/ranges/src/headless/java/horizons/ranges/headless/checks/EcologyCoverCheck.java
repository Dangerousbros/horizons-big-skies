package horizons.ranges.headless.checks;

import static horizons.ranges.headless.checks.EcologyGolden.f32;
import static horizons.ranges.headless.checks.EcologyGolden.f64;

import horizons.ranges.map.Ecology;
import horizons.ranges.map.Surface;
import horizons.ranges.map.World;
import java.util.ArrayList;
import java.util.List;

/**
 * The ground (tests/ground.rs) against Rust: the dry land's cover, the map's slope and the final ground's slope on a
 * grid ({@code land_cover_follows_the_land}); and the surface rule's fields (slope, strata, snow, cover) down columns
 * on a grid and at the first 400 steep columns, where the seams are ({@code seams_are_few_and_in_faces}).
 */
public final class EcologyCoverCheck implements Check {
    @Override
    public String name() {
        return "ecology cover";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        World world = EcologyGolden.world();
        List<String> got = new ArrayList<>();
        for (int z = -6000; z <= 6000; z += 97)
            for (int x = -6000; x <= 6000; x += 97)
                got.add(x + " " + z + " " + f64(Surface.landCover(world, x, z)) + " " + f64(Surface.slope(world, x, z)) + " "
                        + f32(Ecology.groundSlope(world, x, z)));
        boolean ok = EcologyGolden.compare(name(), "ecology-cover.txt", EcologyGolden.read("ecology-cover.txt"), got, out);

        Surface.setCurrent(EcologyGolden.SEED);
        List<String> fields = new ArrayList<>();
        for (int z = -6000; z <= 6000; z += 389)
            for (int x = -6000; x <= 6000; x += 389) fields.add(column(world, x, z, "grid"));
        int steep = 0;
        scan:
        for (int z = -3000; z < 3000; z += 5)
            for (int x = -3000; x < 3000; x += 5) {
                if (Surface.slope(world, x, z) < Surface.STEEP) continue;
                fields.add(column(world, x, z, "steep"));
                if (++steep >= 400) break scan;
            }
        out.add("  ecology cover: " + steep + " steep columns");
        ok &= EcologyGolden.compare(name(), "ecology-fields.txt", EcologyGolden.read("ecology-fields.txt"), fields, out);
        return ok;
    }

    private static String column(World world, int x, int z, String tag) {
        int g = (int) world.column(x, z).ground;
        StringBuilder line = new StringBuilder(tag).append(' ').append(x).append(' ').append(z);
        for (int id : new int[] {0, 3}) line.append(' ').append(f32(Surface.field(id, x + 0.5, 70.0, z + 0.5)));
        int[] extra = {g + 30, 200, 320};
        for (int k = 0; k < (g + 3) - (g - 24) + 1 + extra.length; k++) {
            int y = k <= 27 ? g - 24 + k : extra[k - 28];
            double fx = x + 0.25, fy = y + 0.5, fz = z + 0.75;
            line.append(' ').append(y).append(':').append(f32(Surface.field(1, fx, fy, fz))).append(':')
                    .append(f32(Surface.field(2, fx, fy, fz)));
        }
        return line.toString();
    }
}
