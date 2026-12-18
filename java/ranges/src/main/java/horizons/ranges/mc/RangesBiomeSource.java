package horizons.ranges.mc;

import com.mojang.datafixers.util.Pair;
import com.mojang.serialization.MapCodec;
import com.mojang.serialization.codecs.RecordCodecBuilder;
import horizons.ranges.map.Column;
import horizons.ranges.map.Ecology;
import horizons.ranges.map.World;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import java.util.function.Predicate;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.Holder;
import net.minecraft.core.HolderGetter;
import net.minecraft.core.QuartPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.RegistryOps;
import net.minecraft.resources.ResourceKey;
import net.minecraft.util.Mth;
import net.minecraft.world.level.LevelReader;
import net.minecraft.world.level.levelgen.RandomState;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.biome.Climate;
import net.minecraft.world.level.biome.MultiNoiseBiomeSourceParameterList;
import net.minecraft.world.level.biome.NoiseBiomeResolver;

/**
 * A Ranges world's biomes (port of hooks/biome_source.rs): vanilla's overworld multi-noise table, read with the
 * climate of Ranges' noise router (the map's five values and its depth), plus one entry for each of Ranges' own biomes
 * at the temperature code the map reads where its ecology or its caves choose that biome (out of every vanilla
 * entry's reach, and the nearest there). Ranges' biomes are real biomes ({@code data/ranges/worldgen/biome}, made by
 * DataGen from the vanilla biomes they copy), with their own decoration, colours and names.
 *
 * <p>Vanilla's biomes that Ranges would copy in their place ("chosen": "swap") would be swapped here; no recipe of
 * 1.0 is a swap, so the table's vanilla entries are vanilla's own.
 */
public final class RangesBiomeSource extends BiomeSource {
    public static final MapCodec<RangesBiomeSource> CODEC = RecordCodecBuilder.mapCodec(i -> i.group(
            MultiNoiseBiomeSourceParameterList.CODEC.fieldOf("preset").forGetter(s -> s.preset),
            RegistryOps.retrieveGetter(Registries.BIOME))
            .apply(i, RangesBiomeSource::new));

    private final Holder<MultiNoiseBiomeSourceParameterList> preset;
    private final HolderGetter<Biome> biomes;
    /** Built on first use: while the codec decodes this source, the parameter lists are not yet bound. */
    private volatile Climate.ParameterList<Holder<Biome>> table;

    public RangesBiomeSource(Holder<MultiNoiseBiomeSourceParameterList> preset, HolderGetter<Biome> biomes) {
        this.preset = preset;
        this.biomes = biomes;
    }

    private Climate.ParameterList<Holder<Biome>> table() {
        Climate.ParameterList<Holder<Biome>> t = table;
        if (t != null) return t;
        synchronized (this) {
            if (table != null) return table;
            Climate.ParameterList<Holder<Biome>> vanilla = preset.value().parameters();
            Biomes.keepVanillaClimate(vanilla);
            List<Pair<Climate.ParameterPoint, Holder<Biome>>> entries = new ArrayList<>(vanilla.values());
            Climate.Parameter any = Climate.Parameter.span(-10.0f, 10.0f);
            for (Pair<ResourceKey<Biome>, Float> own : Biomes.ownBiomes(name -> biomes.get(Biomes.key(name)).isPresent())) {
                Optional<Holder.Reference<Biome>> biome = biomes.get(own.getFirst());
                if (biome.isEmpty()) {
                    horizons.ranges.map.World.warnOnce("Ranges: no biome " + own.getFirst().identifier() + "; left out of the table");
                    continue;
                }
                Climate.Parameter at = Climate.Parameter.point(own.getSecond());
                entries.add(Pair.of(new Climate.ParameterPoint(at, any, any, any, any, any, 0L), biome.get()));
            }
            // the cave biomes the bands choose, by code, and the biomes the table gives anywhere else (for /locate)
            List<Pair<Float, Holder<Biome>>> caves = new ArrayList<>();
            for (horizons.ranges.map.caves.Biome.Named n : horizons.ranges.map.caves.Biome.caveBiomes())
                biomes.get(Biomes.key(n.name())).ifPresent(b -> caves.add(Pair.of(n.code(), b)));
            Set<Holder<Biome>> elsewhere = new HashSet<>();
            for (Pair<Climate.ParameterPoint, Holder<Biome>> e : entries) {
                Climate.Parameter at = e.getFirst().temperature();
                boolean caveCode = at.min() == at.max() && caves.stream().anyMatch(c -> Climate.quantizeCoord(c.getFirst()) == at.min());
                if (!caveCode) elsewhere.add(e.getSecond());
            }
            caveCodes = List.copyOf(caves);
            notBanded = Set.copyOf(elsewhere);
            table = t = new Climate.ParameterList<>(entries);
            return t;
        }
    }

    /** The cave biomes the caves' bands choose and their codes (caves::biome), and every biome the table gives elsewhere. */
    private volatile List<Pair<Float, Holder<Biome>>> caveCodes = List.of();
    private volatile Set<Holder<Biome>> notBanded = Set.of();

    /**
     * {@code /locate biome} (and anything else searching the biomes in 3D). Vanilla's search samples every 32 blocks
     * across and every 64 up from the asker's height, which steps over the caves' biomes: they hold bands a few tens
     * of blocks tall (the deep regions from their floor to y -8, the desert caves, oases and ice caverns at their own
     * levels), so whether a column's band is met hangs on the height the command was run from (from y 60 the samples
     * are 60 and -4, and the deep regions' mushroom, crystal and copper caves are never met). Here each column of
     * vanilla's spiral is also asked at the heights of its own bands, where one holds a wanted cave biome; and where
     * only such biomes are wanted (Ranges' own cave biomes, which nothing but the bands gives), the bands alone are read
     * and vanilla's samples skipped, which makes the search several times cheaper on the server thread. Every answer
     * is the biome source's own (the resolver at that quart's corner, which is the place given), so a chunk holds that
     * biome there. The biomes real chunks get are not touched. (Horizon had no such search: its /locate didn't know
     * Ranges' biomes.)
     */
    @Override
    public Pair<BlockPos, Holder<Biome>> findClosestBiome3d(BlockPos origin, int radius, int horizontalStep, int verticalStep,
            Predicate<Holder<Biome>> allowed, RandomState random, LevelReader level) {
        table();
        Set<Holder<Biome>> wanted = possibleBiomes().stream().filter(allowed).collect(Collectors.toUnmodifiableSet());
        List<Float> codes = new ArrayList<>();
        for (Pair<Float, Holder<Biome>> c : caveCodes) if (wanted.contains(c.getSecond())) codes.add(c.getFirst());
        if (wanted.isEmpty() || codes.isEmpty() || !Biomes.OWN)
            return super.findClosestBiome3d(origin, radius, horizontalStep, verticalStep, allowed, random, level);
        boolean bandsOnly = wanted.stream().noneMatch(notBanded::contains);
        World world = World.of(random.seed());
        NoiseBiomeResolver resolver = createCachingResolver(random);
        int[] ys = bandsOnly ? new int[0]
                : Mth.outFromOrigin(origin.getY(), level.getMinY() + 1, level.getMaxY() + 1, verticalStep).toArray();
        int oy = QuartPos.fromBlock(origin.getY());
        // (a first look at only the bands that can hold a wanted code: the deep regions' alone are far cheaper than the
        // desert's, which read the columns round each chunk; the full bands, through the resolver, decide)
        boolean ice = false, desert = false, oasis = false, upper = false, deep = false;
        for (float code : codes) {
            if (code == horizons.ranges.map.caves.Biome.ICE_CODE) ice = true;
            else if (code == horizons.ranges.map.caves.Biome.DESERT_CODE) desert = true;
            else if (code == horizons.ranges.map.caves.Biome.OASIS_CODE) oasis = true;
            else if (code >= horizons.ranges.map.caves.Biome.LUSH_CODE && code <= horizons.ranges.map.caves.Biome.COPPER_CODE) deep = true;
            else upper = true;
        }
        java.util.Map<Long, Optional<horizons.ranges.map.caves.upper.Desert.Oasis>> oases = new java.util.HashMap<>();
        for (BlockPos.MutableBlockPos p : BlockPos.spiralAround(BlockPos.ZERO, Math.floorDiv(radius, horizontalStep), Direction.EAST, Direction.SOUTH)) {
            int x = origin.getX() + p.getX() * horizontalStep, z = origin.getZ() + p.getZ() * horizontalStep;
            int qx = QuartPos.fromBlock(x), qz = QuartPos.fromBlock(z);
            for (int y : ys) {
                Holder<Biome> b = resolver.getNoiseBiome(qx, QuartPos.fromBlock(y), qz);
                if (wanted.contains(b)) return Pair.of(new BlockPos(x, y, z), b);
            }
            // (the column the resolver reads: the quart's corner)
            int bx = QuartPos.toBlock(qx), bz = QuartPos.toBlock(qz);
            Column c = world.cachedColumn(bx, bz);
            boolean desertHere = (desert || oasis) && horizons.ranges.map.caves.upper.Desert.mayHold(world, bx, bz, c, desert, oasis, oases);
            horizons.ranges.map.caves.Biome.Bands bands = horizons.ranges.map.caves.Biome.bandsOf(world, bx, bz, c, ice, desertHere, upper, deep);
            Pair<BlockPos, Holder<Biome>> edge = null;
            for (int i = 0; i < bands.size(); i++) {
                if (!codes.contains(bands.bandCode(i))) continue;
                // the band's quarts under the surface biome's reach, the nearest the asker's height first
                int lo = Math.ceilDiv(bands.bandLo(i), 4), hi = Math.floorDiv(bands.bandHi(i), 4);
                while (hi >= lo && QuartPos.toBlock(hi) >= c.ground - Ecology.SURFACE_DEPTH) hi--;
                if (hi < lo) continue;
                int start = Math.clamp(oy, lo, hi);
                for (int d = 0; d <= hi - lo; d++) {
                    for (int qy : d == 0 ? new int[] {start} : new int[] {start + d, start - d}) {
                        if (qy < lo || qy > hi) continue;
                        Holder<Biome> b = resolver.getNoiseBiome(qx, qy, qz);
                        if (!wanted.contains(b)) continue;
                        Pair<BlockPos, Holder<Biome>> found = Pair.of(new BlockPos(bx, QuartPos.toBlock(qy), bz), b);
                        // (a quart with the biome all round it too: at a band's or region's edge the game's blend of
                        // neighbouring quarts may show the biome next to it at that block)
                        if (wanted.contains(resolver.getNoiseBiome(qx, qy - 1, qz)) && wanted.contains(resolver.getNoiseBiome(qx, qy + 1, qz))
                                && wanted.contains(resolver.getNoiseBiome(qx - 1, qy, qz)) && wanted.contains(resolver.getNoiseBiome(qx + 1, qy, qz))
                                && wanted.contains(resolver.getNoiseBiome(qx, qy, qz - 1)) && wanted.contains(resolver.getNoiseBiome(qx, qy, qz + 1)))
                            return found;
                        if (edge == null) edge = found;
                    }
                }
            }
            if (edge != null) return edge;
        }
        return null;
    }

    @Override
    protected MapCodec<? extends BiomeSource> codec() {
        return CODEC;
    }

    @Override
    protected Stream<Holder<Biome>> collectPossibleBiomes() {
        return table().values().stream().map(Pair::getSecond).distinct();
    }

    @Override
    public NoiseBiomeResolver createResolver(Climate.Sampler sampler) {
        Climate.ParameterList<Holder<Biome>> t = table();
        return (x, y, z) -> t.findValue(sampler.sample(x, y, z));
    }
}
