package horizons.ranges.mc;

import com.mojang.serialization.MapCodec;
import com.mojang.serialization.codecs.RecordCodecBuilder;
import horizons.ranges.map.Column;
import horizons.ranges.map.Surface;
import horizons.ranges.map.World;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.BiConsumer;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Holder;
import net.minecraft.core.HolderGetter;
import net.minecraft.core.HolderLookup;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.RegistryOps;
import net.minecraft.server.level.WorldGenRegion;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.StructureManager;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.ChunkAccess;
import net.minecraft.world.level.chunk.ChunkGenerator;
import net.minecraft.world.level.chunk.ChunkGeneratorStructureState;
import net.minecraft.world.level.levelgen.NoiseBasedChunkGenerator;
import net.minecraft.world.level.levelgen.NoiseColumn;
import net.minecraft.world.level.levelgen.NoiseGeneratorSettings;
import net.minecraft.world.level.levelgen.RandomState;
import net.minecraft.world.level.levelgen.blending.Blender;
import net.minecraft.world.level.levelgen.densityfunction.SamplerContext;
import net.minecraft.world.level.levelgen.placement.PlacedFeature;
import net.minecraft.world.level.levelgen.structure.StructureSet;

/**
 * The Ranges overworld generator, {@code ranges:ranges}: vanilla's noise generator run on Ranges' noise settings
 * ({@code ranges:continents}: vanilla's overworld density functions with the map's fields in place of its climate
 * noises, and Ranges' surface rule before vanilla's), then the map's water, banks, crater and caves made block-exact
 * over it ({@link Fill}, terrain.rs {@code fill_proto}). This is how the released Rust mod ran on Horizon: inside the
 * engine's vanilla generator, through hooks. Here {@link NoiseBasedChunkGenerator} is final, so it is held and called.
 *
 * <p>{@code RandomState.createForGenerator} builds a noise router only for a {@code NoiseBasedChunkGenerator}; the
 * mixin {@code RandomStateMixin} hands it {@link #noise()} for this one, so the router (and through it MapDensity's
 * binding to the map) is the same as vanilla's would be for these settings.
 *
 * <p>Biome decoration: {@link Decoration} gives each biome's settings as Ranges plays them (the stock features renamed,
 * the forms and plants added, the detail, caves, thaw and geothermal steps), without touching vanilla's biomes.
 */
public final class RangesChunkGenerator extends ChunkGenerator {
    public static final MapCodec<RangesChunkGenerator> CODEC = RecordCodecBuilder.mapCodec(i -> i.group(
            BiomeSource.CODEC.fieldOf("biome_source").forGetter(g -> g.biomeSource),
            NoiseGeneratorSettings.CODEC.fieldOf("settings").forGetter(g -> g.settings),
            RegistryOps.retrieveGetter(Registries.PLACED_FEATURE))
            .apply(i, RangesChunkGenerator::new));

    /** Time spent in the map's fill, all threads (ns), and chunks. */
    static final AtomicLong FILL_NS = new AtomicLong(), FILL_CHUNKS = new AtomicLong();

    private final Holder<NoiseGeneratorSettings> settings;
    private final NoiseBasedChunkGenerator noise;
    private volatile World world;

    public RangesChunkGenerator(BiomeSource biomeSource, Holder<NoiseGeneratorSettings> settings, HolderGetter<PlacedFeature> placed) {
        super(biomeSource, Decoration.settings(placed));
        this.settings = settings;
        this.noise = new NoiseBasedChunkGenerator(biomeSource, settings);
    }

    @Override
    protected MapCodec<? extends ChunkGenerator> codec() {
        return CODEC;
    }

    /** The vanilla generator this one runs inside (RandomStateMixin gives it to RandomState). */
    public NoiseBasedChunkGenerator noise() {
        return noise;
    }

    /** The map this generator was bound to (null before {@link #createState}). */
    public World world() {
        return world;
    }

    /** The map of a seed, binding this generator to it (and the surface fields, read by the material rule). */
    World world(RandomState randomState) {
        World w = world;
        long seed = randomState.seed();
        if (w == null || w.seed() != seed) {
            w = World.of(seed);
            world = w;
            Surface.setCurrent(seed);
        }
        return w;
    }

    @Override
    public ChunkGeneratorStructureState createState(HolderLookup<StructureSet> structureSets, RandomState randomState, long legacyLevelSeed) {
        world(randomState);
        return super.createState(structureSets, randomState, legacyLevelSeed);
    }

    @Override
    public ChunkPos getOrigin(RandomState randomState) {
        return noise.getOrigin(randomState);
    }

    @Override
    public CompletableFuture<ChunkAccess> buildTerrain(ChunkAccess chunk, Blender blender, RandomState randomState,
            StructureManager structureManager, WorldGenRegion carverBiomeRegion, Set<Holder<Biome>> possibleBiomes) {
        World w = world(randomState);
        return noise.buildTerrain(chunk, blender, randomState, structureManager, carverBiomeRegion, possibleBiomes)
                .thenApply(c -> {
                    long t0 = System.nanoTime();
                    Fill.fillProto(w, c, structureManager);
                    FILL_NS.addAndGet(System.nanoTime() - t0);
                    FILL_CHUNKS.incrementAndGet();
                    return c;
                });
    }

    @Override
    public void spawnOriginalMobs(WorldGenRegion region) {
        noise.spawnOriginalMobs(region);
    }

    @Override
    public int getGenDepth() {
        return noise.getGenDepth();
    }

    @Override
    public int getSeaLevel() {
        return noise.getSeaLevel();
    }

    @Override
    public int getMinY() {
        return noise.getMinY();
    }

    private static final BlockState WATER = Blocks.WATER.defaultBlockState(), AIR = Blocks.AIR.defaultBlockState();

    /**
     * Vanilla's column with the map's water over its ground, as {@link Fill} cuts it (terrain.rs {@code far_water}):
     * water from the water's bottom up to its level, air CLEAR_OVER over it. Structures and the spawn search read it.
     */
    @Override
    public NoiseColumn getBaseColumn(int x, int z, LevelHeightAccessor heightAccessor, RandomState randomState) {
        NoiseColumn col = noise.getBaseColumn(x, z, heightAccessor, randomState);
        int[] span = Fill.waterSpan(world(randomState).cachedColumn(x, z));
        if (span == null) return col;
        int lo = span[1], hi = span[0] + 1, clear = hi + Fill.CLEAR_OVER;
        // (26.4's NoiseColumn sets no air once a block is set: the column is made again, the channel cut in it)
        NoiseColumn out = new NoiseColumn(col.minBlockY(), col.sizeY());
        for (int i = 0; i < col.sizeY(); i++) {
            int y = col.blockY(i);
            BlockState s = y >= lo && y < clear ? (y < hi ? WATER : AIR) : col.getBlockForIndex(i);
            if (s == NoiseColumn.SOLID) out.setSolid(y);
            else if (s != NoiseColumn.AIR && !s.isAir()) out.setFluid(y, s);
        }
        return out;
    }

    @Override
    public void addDebugScreenInfo(BiConsumer<String, String> out, RandomState randomState, BlockPos pos, SamplerContext context) {
        noise.addDebugScreenInfo(out, randomState, pos, context);
        Column c = world(randomState).cachedColumn(pos.getX(), pos.getZ());
        out.accept("Ranges", String.format("ground %.1f water %s to sea %.0f", c.ground,
                c.water == Column.DRY ? "-" : String.format("%.1f", c.water), c.toSea));
    }

    /** Vanilla's spawns, and the sniffers of the deep lush regions ({@link Spawns}, glue.rs potential_spawns). */
    @Override
    public net.minecraft.util.random.WeightedList<net.minecraft.world.level.biome.MobSpawnSettings.SpawnerData> getMobsAt(
            net.minecraft.world.level.Level level, StructureManager structures, net.minecraft.world.entity.MobCategory category, BlockPos pos) {
        var vanilla = super.getMobsAt(level, structures, category, pos);
        World w = world;
        return w == null ? vanilla : Spawns.withSniffers(w, level, category, pos, vanilla);
    }
}
