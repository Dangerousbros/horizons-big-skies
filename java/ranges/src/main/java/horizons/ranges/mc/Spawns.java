package horizons.ranges.mc;

import horizons.ranges.map.World;
import horizons.ranges.map.caves.deep.Deep;
import horizons.ranges.map.caves.deep.Region;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.util.random.WeightedList;
import net.minecraft.util.valueproviders.UniformInt;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.MobCategory;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.biome.MobSpawnSettings;
import net.minecraft.world.phys.AABB;

/**
 * Sniffers in the deep lush regions (glue.rs {@code potential_spawns}, docs/caves.md 11): offered among the ambient
 * spawns (the bats', whose cap counts bats only) at a spot that suits one: in a deep lush region's band, air at its
 * feet and two blocks over them, on a 3 x 3 of moss, clay or dirt with the 3 x 3 over it clear for its wide body, and
 * fewer than SNIFFERS_NEAR sniffers within SNIFFER_REACH. The lush caves' biome itself is vanilla's, unchanged.
 */
final class Spawns {
    private Spawns() {}

    static final int SNIFFERS_NEAR = 2;
    static final double SNIFFER_REACH = 96.0;
    private static final MobSpawnSettings.SpawnerData SNIFFER = new MobSpawnSettings.SpawnerData(net.minecraft.world.entity.EntityTypes.SNIFFER, UniformInt.of(1, 2));

    private static String name(Level level, BlockPos p) {
        return BuiltInRegistries.BLOCK.getKey(level.getBlockState(p).getBlock()).toString();
    }

    private static boolean air(String n) {
        return n.equals("minecraft:air") || n.equals("minecraft:cave_air");
    }

    private static boolean clear(String n) {
        return air(n) || n.equals("minecraft:moss_carpet") || n.equals("minecraft:short_grass") || n.equals("minecraft:fern");
    }

    private static boolean floor(String n) {
        return switch (n) {
            case "minecraft:moss_block", "minecraft:clay", "minecraft:rooted_dirt", "minecraft:dirt", "minecraft:grass_block" -> true;
            default -> false;
        };
    }

    static WeightedList<MobSpawnSettings.SpawnerData> withSniffers(World world, Level level, MobCategory category, BlockPos pos,
            WeightedList<MobSpawnSettings.SpawnerData> vanilla) {
        int x = pos.getX(), y = pos.getY(), z = pos.getZ();
        if (category != MobCategory.AMBIENT || level.dimension() != Level.OVERWORLD || y > Deep.TOP) return vanilla;
        // the cheap reads first: most spots asked are in the rock
        if (!air(name(level, pos)) || !floor(name(level, pos.below())) || !air(name(level, pos.above()))
                || !air(name(level, pos.above(2)))) return vanilla;
        Region.Band band = Region.biomeBand(world, x, z);
        if (band == null || band.style() != Region.Style.LUSH || y < band.lo() || y > band.hi()) return vanilla;
        for (int dz = -1; dz <= 1; dz++)
            for (int dx = -1; dx <= 1; dx++) {
                if (!floor(name(level, new BlockPos(x + dx, y - 1, z + dz))) || !clear(name(level, new BlockPos(x + dx, y, z + dz)))
                        || !clear(name(level, new BlockPos(x + dx, y + 1, z + dz)))) return vanilla;
            }
        double r = SNIFFER_REACH;
        int near = level.getEntities(net.minecraft.world.entity.EntityTypes.SNIFFER, new AABB(pos).inflate(r), e -> e.distanceToSqr(x + 0.5, y, z + 0.5) < r * r).size();
        if (near >= SNIFFERS_NEAR) return vanilla;
        // one or two, rarely: the bats' weight is 10
        return WeightedList.<MobSpawnSettings.SpawnerData>builder().addAll(vanilla).add(SNIFFER, 2).build();
    }
}
