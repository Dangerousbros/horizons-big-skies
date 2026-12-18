package horizons.ranges.mc;

import horizons.ranges.map.Ecology;
import horizons.ranges.map.Plants;
import horizons.ranges.map.Surface;
import horizons.ranges.map.Trees;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Function;
import net.minecraft.core.Holder;
import net.minecraft.core.HolderGetter;
import net.minecraft.core.HolderSet;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.BiomeGenerationSettings;
import net.minecraft.world.level.levelgen.placement.PlacedFeature;

/**
 * Each biome's decoration as a Ranges world plays it (terrain.rs {@code with_trees}): vanilla's tree features renamed
 * to their stock copies ({@code ranges:stock/NAME}, placed only in the groves), the tree library's forms and the plant
 * library added to the vegetal step, the small-scale detail at the local step, the caves' decoration underground, the
 * thaw in the cold biomes and the geothermal patches last. A vanilla world never sees it: the generator
 * {@link RangesChunkGenerator} hands this to ChunkGenerator, whose biomes keep their own settings for everyone else.
 */
public final class Decoration {
    private Decoration() {}

    public static final String DETAIL = "ranges:ground/detail";
    public static final String CAVES = "ranges:ground/caves";
    public static final String GEOTHERMAL = "ranges:ground/geothermal";
    public static final String THAW = "ranges:ground/thaw";

    static final int LOCAL = 3, UNDERGROUND = 7, VEGETAL = 9, TOP_LAYER = 10;
    static final String[] COLD = {"snowy", "frozen", "grove", "jagged", "ice_spikes", "windswept", "taiga"};
    static final String[] NOT_OVERWORLD = {"nether_wastes", "soul_sand_valley", "crimson_forest", "warped_forest",
            "basalt_deltas", "the_end", "end_highlands", "end_midlands", "small_end_islands", "end_barrens", "the_void"};

    /** ranges:stock/NAME for vanilla's minecraft:NAME. */
    static String stockName(String vanilla) {
        return "ranges:stock/" + (vanilla.startsWith("minecraft:") ? vanilla.substring(10) : vanilla);
    }

    /** The getter ChunkGenerator calls for a biome's settings (memoised by it, a biome once). */
    public static Function<Holder<Biome>, BiomeGenerationSettings> settings(HolderGetter<PlacedFeature> placed) {
        Map<Holder<Biome>, BiomeGenerationSettings> made = new ConcurrentHashMap<>();
        return biome -> made.computeIfAbsent(biome, b -> withTrees(b, placed));
    }

    private static boolean contains(String[] list, String name) {
        for (String s : list) if (name.contains(s)) return true;
        return false;
    }

    static BiomeGenerationSettings withTrees(Holder<Biome> biome, HolderGetter<PlacedFeature> placed) {
        BiomeGenerationSettings vanilla = biome.value().getGenerationSettings();
        if (!Ecology.treesOn()) return vanilla;
        String name = biome.unwrapKey().map(k -> k.identifier().toString()).orElse("");
        HashSet<String> stock = new HashSet<>(Arrays.asList(Trees.STOCK));
        List<List<Holder<PlacedFeature>>> steps = new ArrayList<>();
        for (HolderSet<PlacedFeature> step : vanilla.features()) {
            List<Holder<PlacedFeature>> list = new ArrayList<>();
            for (Holder<PlacedFeature> f : step) {
                String n = f.unwrapKey().map(k -> k.identifier().toString()).orElse("");
                Holder<PlacedFeature> s = stock.contains(n) ? feature(placed, stockName(n)) : null;
                list.add(s != null ? s : f);
            }
            steps.add(list);
        }
        // the forms the biome has (in FORMS order, the same in every biome)
        for (Trees.Biome tb : Trees.BIOMES)
            if (tb.name().equals(name) && tb.forms().length > 0) {
                int[] sorted = tb.forms().clone();
                Arrays.sort(sorted);
                for (int i : sorted) add(steps, VEGETAL, feature(placed, Trees.FORMS[i].name()));
            }
        // the plant library after the trees, in one global order
        if (Ecology.plantsOn())
            for (Plants.Biome pb : Plants.BIOMES)
                if (pb.name().equals(name) && pb.plants().length > 0) {
                    int[] sorted = pb.plants().clone();
                    Arrays.sort(sorted);
                    for (int i : sorted) add(steps, VEGETAL, feature(placed, Plants.PLANTS[i].name()));
                }
        boolean overworld = !contains(NOT_OVERWORLD, name);
        if (overworld) {
            add(steps, LOCAL, feature(placed, DETAIL));
            add(steps, UNDERGROUND, feature(placed, CAVES));
        }
        if (Surface.groundOn() && contains(COLD, name)) add(steps, TOP_LAYER, feature(placed, THAW));
        if (overworld) add(steps, TOP_LAYER, feature(placed, GEOTHERMAL));
        BiomeGenerationSettings.PlainBuilder out = new BiomeGenerationSettings.PlainBuilder();
        for (var c : vanilla.getCarvers()) out.addCarver(c);
        for (int s = 0; s < steps.size(); s++)
            for (Holder<PlacedFeature> f : steps.get(s)) out.addFeature(s, f);
        return out.build();
    }

    private static void add(List<List<Holder<PlacedFeature>>> steps, int step, Holder<PlacedFeature> f) {
        if (f == null) return;
        while (steps.size() <= step) steps.add(new ArrayList<>());
        steps.get(step).add(f);
    }

    private static Holder<PlacedFeature> feature(HolderGetter<PlacedFeature> placed, String id) {
        Optional<? extends Holder<PlacedFeature>> h = placed.get(ResourceKey.create(Registries.PLACED_FEATURE, Identifier.parse(id)));
        if (h.isEmpty()) {
            horizons.ranges.map.World.warnOnce("ranges: no placed feature " + id);
            return null;
        }
        return h.get();
    }
}
