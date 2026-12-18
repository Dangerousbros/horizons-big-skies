package horizons.ranges.headless.checks;

import static horizons.ranges.headless.checks.EcologyGolden.bit;
import static horizons.ranges.headless.checks.EcologyGolden.f32;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ecology;
import horizons.ranges.map.World;
import java.util.ArrayList;
import java.util.List;

/**
 * The palette (tests/ecology.rs {@code palette_is_chosen_from_the_map}) against Rust: the biomes' codes, and at a grid
 * of columns every choice the palette makes (the surface biome, class, aridity and the dry fringe, the spruce shore,
 * the riverwood, the biome by y and the temperature field about the surface). Also the Rust test's own invariants:
 * land always has a biome, the sea floor never, and every code is out of vanilla's range.
 */
public final class EcologySurfaceCheck implements Check {
    @Override
    public String name() {
        return "ecology surface";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        World world = EcologyGolden.world();
        List<String> got = new ArrayList<>();
        var biomes = Ecology.biomes();
        int k = 0;
        for (var e : biomes.entrySet()) got.add("code " + k++ + " " + e.getKey() + " " + f32(e.getValue()));
        boolean ok = true;
        int land = 0, chosen = 0;
        for (int z = -7000; z <= 7000; z += 211)
            for (int x = -7000; x <= 7000; x += 211) {
                Column c = world.column(x, z);
                int b = Ecology.surface(world, x, z, c);
                int g = (int) c.ground;
                int depth = (int) Ecology.SURFACE_DEPTH;
                got.add(x + " " + z + " " + b + " " + Ecology.klass(c) + " " + f32(Ecology.aridity(c)) + " "
                        + bit(Ecology.arid(c)) + " " + f32(Ecology.fringeReach(world.seed(), x, z)) + " "
                        + bit(Ecology.inFringe(world, x, z, c)) + " " + bit(Ecology.spruceShore(world, x, z, c)) + " "
                        + bit(Ecology.riverwood(world, x, z, c)) + " " + Ecology.biome(world, x, z, c, g + 40) + " "
                        + Ecology.biome(world, x, z, c, g - depth + 1) + " " + Ecology.biome(world, x, z, c, g - depth - 4)
                        + " " + f32(Ecology.temperatureField(world, x, z, c, g)) + " "
                        + f32(Ecology.temperatureField(world, x, z, c, g - 40)) + " " + f32(Ecology.fieldValue(c, b, g - 15)));
                if (c.ground >= Ecology.SEA) {
                    land++;
                    if (b >= 0) chosen++;
                }
                if (c.ground < Ecology.SEA - 1.0f && c.toSea <= 0.0f && b >= 0) ok = false;
            }
        for (int i = 0; i < Ecology.NAMES.length; i++) if (Ecology.code(i) < Ecology.CODE_FLOOR) ok = false;
        if (chosen != land) ok = false;
        out.add("  ecology surface: " + land + " land columns, " + chosen + " with a palette biome; invariants "
                + (ok ? "hold" : "BROKEN"));
        return EcologyGolden.compare(name(), "ecology-surface.txt", EcologyGolden.read("ecology-surface.txt"), got, out) & ok;
    }
}
