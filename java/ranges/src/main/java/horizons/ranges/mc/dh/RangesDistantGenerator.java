package horizons.ranges.mc.dh;

import com.seibel.distanthorizons.api.DhApi;
import com.seibel.distanthorizons.api.enums.worldGeneration.EDhApiDistantGeneratorMode;
import com.seibel.distanthorizons.api.enums.worldGeneration.EDhApiWorldGeneratorReturnType;
import com.seibel.distanthorizons.api.interfaces.block.IDhApiBiomeWrapper;
import com.seibel.distanthorizons.api.interfaces.block.IDhApiBlockStateWrapper;
import com.seibel.distanthorizons.api.interfaces.override.worldGenerator.IDhApiWorldGenerator;
import com.seibel.distanthorizons.api.interfaces.world.IDhApiLevelWrapper;
import com.seibel.distanthorizons.api.enums.worldGeneration.EDhApiWorldGenerationStep;
import com.seibel.distanthorizons.api.objects.data.IDhApiFullDataSource;
import com.seibel.distanthorizons.api.objects.data.DhApiTerrainDataPoint;
import horizons.ranges.map.Column;
import horizons.ranges.map.Glaciers;
import horizons.ranges.map.Surface;
import horizons.ranges.map.World;
import horizons.ranges.mc.Fill;
import horizons.ranges.mc.RangesChunkGenerator;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.function.Consumer;
import java.util.concurrent.ConcurrentHashMap;
import net.minecraft.core.Holder;
import net.minecraft.core.registries.Registries;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.levelgen.RandomState;

/**
 * Distant Horizons' far terrain of a Ranges overworld, drawn from Ranges' map (as Horizon's own far terrain was): each
 * column's ground, landforms included, the water the map holds over it, its top block (the map's cover where it has
 * one, ice on a glacier, snow over the snow line, else the biome's ground) and the biome at the surface for DH's
 * colours. No caves, trees or structures: those come in as the player's own chunks are generated, which DH then reads
 * as it does any chunk. A column costs a map read (cached tiles) and a biome lookup per 4 x 4.
 */
final class RangesDistantGenerator implements IDhApiWorldGenerator {
    /** How deep under the top block the ground's subsoil goes before stone (blocks). */
    static final int SUBSOIL = 3;

    private final ServerLevel level;
    private final RangesChunkGenerator generator;
    private final IDhApiLevelWrapper wrapper;
    private final RandomState randomState;
    private final int minY, maxY, seaLevel;
    private final ConcurrentHashMap<BlockState, IDhApiBlockStateWrapper> blocks = new ConcurrentHashMap<>();
    private final ConcurrentHashMap<Holder<Biome>, IDhApiBiomeWrapper> biomes = new ConcurrentHashMap<>();

    RangesDistantGenerator(ServerLevel level, RangesChunkGenerator generator, IDhApiLevelWrapper wrapper) {
        this.level = level;
        this.generator = generator;
        this.wrapper = wrapper;
        this.randomState = level.getChunkSource().randomState();
        this.minY = level.getMinY();
        this.maxY = level.getMaxY();
        this.seaLevel = generator.getSeaLevel();
    }

    /** The finest data DH may ask for: one block a column. */
    @Override
    public byte getSmallestDataDetailLevel() {
        return 0;
    }

    /**
     * The coarsest: one column for 512 x 512 blocks (DH's region). Far data is sampled from the map at its own size,
     * one map read a data column, so DH need not make every block's chunk to draw land kilometres away.
     */
    @Override
    public byte getLargestDataDetailLevel() {
        return 9;
    }

    /**
     * Data sources, not API chunks: in DH 3.4.1 an API chunk's data is stored at block detail but never marked to be
     * merged into the coarser levels that DH draws far away, so a far generator of API chunks shows only the land near
     * the camera. A data source is marked both ways.
     */
    @Override
    public EDhApiWorldGeneratorReturnType getReturnType() {
        return EDhApiWorldGeneratorReturnType.API_DATA_SOURCES;
    }

    @Override
    public boolean runApiValidation() {
        return false;
    }

    @Override
    public void preGeneratorTaskStart() {}

    @Override
    public void close() {}

    private IDhApiBlockStateWrapper block(BlockState s) {
        if (s.isAir()) return DhApi.Delayed.wrapperFactory.getAirBlockStateWrapper();
        return blocks.computeIfAbsent(s, k -> DhApi.Delayed.wrapperFactory.getBlockStateWrapper(new Object[] {k}, wrapper));
    }

    private IDhApiBiomeWrapper biome(Holder<Biome> b) {
        return biomes.computeIfAbsent(b, k -> DhApi.Delayed.wrapperFactory.getBiomeWrapper(new Object[] {k}, wrapper));
    }

    @Override
    public CompletableFuture<Void> generateLod(int chunkPosMinX, int chunkPosMinZ, int lodPosX, int lodPosZ,
            byte detailLevel, IDhApiFullDataSource source, EDhApiDistantGeneratorMode generatorMode,
            ExecutorService pool, Consumer<IDhApiFullDataSource> result) {
        return CompletableFuture.runAsync(() -> {
            long t0 = System.nanoTime();
            try {
                fill(chunkPosMinX << 4, chunkPosMinZ << 4, detailLevel, source);
                result.accept(source);
            } finally {
                DistantHorizons.CHUNKS.incrementAndGet();
                DistantHorizons.LEVELS.incrementAndGet(detailLevel & 15);
                DistantHorizons.NANOS.addAndGet(System.nanoTime() - t0);
            }
        }, pool);
    }

    /** Fills a data source whose first column's corner is (x0, z0), each column 2^detail blocks wide. */
    private void fill(int x0, int z0, byte detail, IDhApiFullDataSource source) {
        World world = generator.world();
        if (world == null) return;
        var resolver = generator.getBiomeSource().createUncachedResolver(randomState);
        int width = source.getWidthInDataColumns(), step = 1 << detail, half = step >> 1;
        @SuppressWarnings("unchecked")
        Holder<Biome>[] cell = detail < 2 ? new Holder[width * width] : null;
        IDhApiBlockStateWrapper stone = block(Fill.state("minecraft:stone")), water = block(Fill.state("minecraft:water")),
                air = block(Fill.state("minecraft:air"));
        for (int rz = 0; rz < width; rz++)
            for (int rx = 0; rx < width; rx++) {
                // a column stands for its cell: read the map at the cell's middle block
                int x = x0 + rx * step + half, z = z0 + rz * step + half;
                Column c = detail == 0 ? world.cachedColumn(x, z) : world.column(x, z);
                int top = Math.clamp((int) Math.floor(c.ground), minY + 1, maxY - 2);
                Holder<Biome> b;
                if (cell != null) {
                    // finer than 4 blocks a column: one biome lookup per 4 x 4 blocks, as the game stores them
                    int k = ((rz * step) >> 2) * width + ((rx * step) >> 2);
                    if (cell[k] == null) cell[k] = resolver.getNoiseBiome(((x & ~3) + 2) >> 2, top >> 2, ((z & ~3) + 2) >> 2);
                    b = cell[k];
                } else {
                    b = resolver.getNoiseBiome(x >> 2, top >> 2, z >> 2);
                }
                IDhApiBiomeWrapper biome = biome(b);
                int[] span = Fill.waterSpan(c);
                // the open sea: vanilla's aquifers fill it to sea level in the game's chunks, so draw it here
                if (span == null && top < seaLevel - 1) span = new int[] {seaLevel - 1, top + 1};
                BlockState surface = topBlock(world, x, z, c, b, span != null);
                List<DhApiTerrainDataPoint> col = new ArrayList<>(5);
                int stoneTop = top - SUBSOIL;
                // stone, subsoil, the top block, any water, then air to the top
                col.add(point(detail, minY, stoneTop, stone, 0, biome));
                col.add(point(detail, stoneTop, top, block(subsoil(surface)), 0, biome));
                col.add(point(detail, top, top + 1, block(surface), span == null ? 15 : 0, biome));
                int airFrom = top + 1;
                if (span != null && span[0] >= airFrom) {
                    col.add(point(detail, airFrom, span[0] + 1, water, 15, biome));
                    airFrom = span[0] + 1;
                }
                col.add(point(detail, airFrom, maxY, air, 15, biome));
                source.setApiDataPointColumn(rx, rz, EDhApiWorldGenerationStep.LIGHT, col);
            }
    }

    /** A data point between two block heights, given relative to the level's bottom as a data source stores them. */
    private DhApiTerrainDataPoint point(byte detail, int bottom, int top, IDhApiBlockStateWrapper block, int sky,
            IDhApiBiomeWrapper biome) {
        return DhApiTerrainDataPoint.create(detail, 0, sky, bottom - minY, top - minY, block, biome);
    }

    /** The column's top block. */
    static BlockState topBlock(World world, int x, int z, Column c, Holder<Biome> biome, boolean wet) {
        if (wet) {
            String bed = bedName(c.bed);
            return Fill.state(bed != null ? bed : c.ground < 40.0f ? "minecraft:gravel" : "minecraft:sand");
        }
        if (Glaciers.ice(world, x, z).t() > 0.0) return Fill.state("minecraft:packed_ice");
        double cover = Surface.landCover(world, x, z);
        if (cover >= 0.0) {
            String b = coverName(cover);
            if (b != null) return Fill.state(b);
        }
        if (c.ground > Surface.snowLine(c.temperature)) return Fill.state("minecraft:snow_block");
        return Fill.state(biomeGround(biome));
    }

    static String bedName(int bed) {
        return switch (bed) {
            case World.GRAVEL -> "minecraft:gravel";
            case World.SAND -> "minecraft:sand";
            case World.CLAY -> "minecraft:clay";
            case World.MUD -> "minecraft:mud";
            case World.DIRT -> "minecraft:dirt";
            case World.COARSE_DIRT -> "minecraft:coarse_dirt";
            default -> null;
        };
    }

    /** A map cover code's block (Surface's cover codes; the beds' below 10), or null for the biome's ground. */
    static String coverName(double code) {
        int k = (int) code;
        if (k == 1) return "minecraft:moss_block";
        if (k == World.STONE) return "minecraft:stone";
        if (k < 10) return bedName(k);
        if (code == Surface.PODZOL) return "minecraft:podzol";
        if (code == Surface.ROOTED_DIRT) return "minecraft:rooted_dirt";
        if (code == Surface.COBBLESTONE) return "minecraft:cobblestone";
        if (code == Surface.MOSSY_COBBLESTONE) return "minecraft:mossy_cobblestone";
        if (code == Surface.PACKED_ICE) return "minecraft:packed_ice";
        if (code == Surface.RED_SAND) return "minecraft:red_sand";
        if (code == Surface.SANDSTONE) return "minecraft:sandstone";
        if (code == Surface.TERRACOTTA) return "minecraft:terracotta";
        if (code == Surface.OUTCROP || code == Surface.FORM_ROCK) return "minecraft:stone";
        if (code == Surface.MAGMA) return "minecraft:magma_block";
        if (code == Surface.BASALT_TOP || code == Surface.FORM_BASALT) return "minecraft:basalt";
        if (code == Surface.BLUE_ICE) return "minecraft:blue_ice";
        if (code == Surface.TUFF) return "minecraft:tuff";
        if (code == Surface.BLACKSTONE) return "minecraft:blackstone";
        if (code == Surface.ANDESITE) return "minecraft:andesite";
        return null;
    }

    /** The ground a biome draws at a distance (its surface rule's top, near enough at DH's distances). */
    static String biomeGround(Holder<Biome> biome) {
        String n = biome.unwrapKey().map(k -> k.identifier().getPath()).orElse("");
        if (n.contains("badlands")) return "minecraft:red_sand";
        if (n.contains("desert") || n.contains("beach") && !n.contains("snowy")) return "minecraft:sand";
        if (n.contains("snowy") || n.contains("frozen") || n.contains("ice") || n.contains("grove")) return "minecraft:snow_block";
        if (n.contains("mangrove")) return "minecraft:mud";
        if (n.contains("mushroom")) return "minecraft:mycelium";
        if (n.contains("stony") || n.contains("peaks") || n.contains("windswept_gravelly")) return "minecraft:stone";
        if (n.contains("ocean") || n.contains("river")) return "minecraft:sand";
        if (n.contains("old_growth")) return "minecraft:podzol";
        return "minecraft:grass_block";
    }

    static String subsoilName(BlockState top) {
        String n = net.minecraft.core.registries.BuiltInRegistries.BLOCK.getKey(top.getBlock()).getPath();
        return switch (n) {
            case "grass_block", "podzol", "mycelium", "rooted_dirt", "moss_block" -> "minecraft:dirt";
            case "sand" -> "minecraft:sandstone";
            case "red_sand" -> "minecraft:terracotta";
            case "snow_block" -> "minecraft:snow_block";
            default -> net.minecraft.core.registries.BuiltInRegistries.BLOCK.getKey(top.getBlock()).toString();
        };
    }

    private static BlockState subsoil(BlockState top) {
        return Fill.state(subsoilName(top));
    }
}
