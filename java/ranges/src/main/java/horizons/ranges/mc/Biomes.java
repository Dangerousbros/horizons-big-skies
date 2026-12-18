package horizons.ranges.mc;

import com.mojang.datafixers.util.Pair;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.Climate;
import net.minecraft.world.level.levelgen.densityfunction.DensityBuffer;
import net.minecraft.world.level.levelgen.densityfunction.DensityVolume;
import net.minecraft.core.Holder;
import net.minecraft.resources.ResourceKey;
import horizons.ranges.map.Column;
import horizons.ranges.map.Ecology;
import horizons.ranges.map.World;

/**
 * The biome code the map's temperature carries (port of terrain.rs's `Temperature` sampling, `cave_code`,
 * `keep_vanilla_climate`, `vanilla_deep_dark`, `proof_on`): near the surface the temperature is the code of the biome
 * Ranges' ecology chooses there (continents::ecology), and under the ground the code of a cave biome where the caves
 * choose one (continents::caves::biome bands), never where vanilla's own table gives the deep dark. The biome source
 * ({@link RangesBiomeSource}) has an entry at each code, out of every vanilla entry's reach.
 */
final class Biomes {
    private Biomes() {}

    /** `RANGES_OWN_BIOMES=off`: the map's plain temperature, and no biome chosen by rule (terrain.rs `proof_on`). */
    static final boolean OWN = !"off".equals(trim(System.getenv("RANGES_OWN_BIOMES")));

    static String trim(String s) {
        return s == null ? null : s.trim();
    }

    /** Vanilla's multi-noise table, each entry marked whether it is the deep dark (kept by the biome source). */
    private static volatile Climate.ParameterList<Boolean> vanillaTable;

    static void keepVanillaClimate(Climate.ParameterList<Holder<Biome>> vanilla) {
        List<Pair<Climate.ParameterPoint, Boolean>> marked = new ArrayList<>();
        for (Pair<Climate.ParameterPoint, Holder<Biome>> e : vanilla.values())
            marked.add(Pair.of(e.getFirst(), e.getSecond().is(net.minecraft.world.level.biome.Biomes.DEEP_DARK)));
        vanillaTable = new Climate.ParameterList<>(marked);
    }

    /** Whether vanilla's table gives the deep dark at a column's block y, the temperature there being t. */
    static boolean vanillaDeepDark(Column c, int y, float temperature) {
        Climate.ParameterList<Boolean> table = vanillaTable;
        if (table == null) return false;
        float offset = MapDensity.Kind.OFFSET.columnValue(c, y);
        float depth = offset + 1.5f - 3.0f * (y + 64.0f) / 384.0f;
        return table.findValue(Climate.target(temperature, c.humidity, c.continentalness, c.erosion, depth, c.weirdness));
    }

    /** terrain.rs `cave_code`. */
    static float caveCode(Column c, horizons.ranges.map.caves.Biome.Bands bands, int y, float value) {
        float code = bands.code(c, y);
        return !Float.isNaN(code) && !vanillaDeepDark(c, y, value) ? code : value;
    }

    /** The temperature field at one block. */
    static float temperatureAt(World world, int x, int y, int z) {
        Column c = world.cachedColumn(x, z);
        if (!OWN) return c.temperature;
        float value = Ecology.temperatureField(world, x, z, c, y);
        // (the cave biomes only in their bands, under the surface biome's reach)
        if (y >= c.ground - Ecology.SURFACE_DEPTH) return value;
        return caveCode(c, horizons.ranges.map.caves.Biome.bands(world, x, z, c), y, value);
    }

    /** The temperature field down one column of a volume: the palette's choice once, then each y's value. */
    static void temperatureColumn(World world, int x, int z, DensityVolume v, int ix, int iz, DensityBuffer buffer) {
        Column c = world.cachedColumn(x, z);
        int sy = v.sizeY();
        if (!OWN) {
            for (int iy = 0; iy < sy; iy++) buffer.set(v.indexUnchecked(ix, iy, iz), c.temperature);
            return;
        }
        int chosen = Ecology.surface(world, x, z, c);
        int low = v.blockY(0);
        horizons.ranges.map.caves.Biome.Bands bands = low <= c.ground - Ecology.SURFACE_DEPTH
                ? horizons.ranges.map.caves.Biome.bands(world, x, z, c) : horizons.ranges.map.caves.Biome.Bands.EMPTY;
        for (int iy = 0; iy < sy; iy++) {
            int y = v.blockY(iy);
            buffer.set(v.indexUnchecked(ix, iy, iz), caveCode(c, bands, y, Ecology.fieldValue(c, chosen, y)));
        }
    }

    /** Ranges' own biomes by name and the temperature code that selects each (terrain.rs `own_biomes`). */
    static List<Pair<ResourceKey<Biome>, Float>> ownBiomes(java.util.function.Predicate<String> ours) {
        List<Pair<ResourceKey<Biome>, Float>> list = new ArrayList<>();
        if (!OWN) return list;
        for (var n : Ecology.biomes().entrySet())
            if (n.getKey().startsWith("minecraft:") || ours.test(n.getKey())) list.add(Pair.of(key(n.getKey()), n.getValue()));
        for (var n : horizons.ranges.map.caves.Biome.caveBiomes()) list.add(Pair.of(key(n.name()), n.code()));
        return list;
    }

    static ResourceKey<Biome> key(String name) {
        return ResourceKey.create(net.minecraft.core.registries.Registries.BIOME, net.minecraft.resources.Identifier.parse(name));
    }
}
