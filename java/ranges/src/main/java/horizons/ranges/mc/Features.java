package horizons.ranges.mc;

import horizons.ranges.map.Column;
import horizons.ranges.map.Detail;
import horizons.ranges.map.Ecology;
import horizons.ranges.map.Geothermal;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
import horizons.ranges.map.Plants;
import horizons.ranges.map.Species;
import horizons.ranges.map.Trees;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.Restyle;
import horizons.ranges.map.caves.deep.Deep;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.IntBinaryOperator;
import net.minecraft.core.BlockPos;
import net.minecraft.core.SectionPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.server.level.WorldGenRegion;
import net.minecraft.world.level.WorldGenLevel;
import net.minecraft.world.level.biome.Biomes;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.ChunkAccess;
import net.minecraft.world.level.chunk.status.ChunkStatus;
import net.minecraft.world.level.levelgen.Heightmap;
import net.minecraft.world.level.levelgen.placement.PlacedFeature;
import net.minecraft.world.level.levelgen.placement.PlacementContext;
import net.minecraft.world.level.levelgen.structure.BoundingBox;
import net.minecraft.world.level.levelgen.structure.StructureStart;

/**
 * Ranges' say on each feature a Ranges world places: the head of vanilla's biome filter ({@code BiomeFilterMixin}),
 * a port of hooks/feature_terrain.rs with what it calls in terrain.rs ({@code feature_allowed}, {@code in_water},
 * {@code species_plan}, {@code vanilla_feature_in_water}, {@code vanilla_fluid_allowed}, {@code detail_plan},
 * {@code caves_plan}, {@code geothermal_blocks_tree}, {@code geothermal_plan}). The no_op features Ranges places
 * (detail, caves, geothermal, the species) are built here and answer false, as on Horizon.
 */
public final class Features {
    private Features() {}

    /** An exposed spring is kept with this chance near water (within SPRING_NEAR blocks), and with this one elsewhere. */
    static final float SPRING_NEAR = 10.0f, SPRING_BY_WATER = 0.5f, SPRING_DRY = 0.12f;
    private static final boolean FLUIDS_ON = !"off".equals(env("RANGES_FLUIDS"));
    private static final boolean GEOTHERMAL_ON = !"off".equals(env("RANGES_GEOTHERMAL"));

    private static String env(String k) {
        String v = System.getenv(k);
        return v == null ? null : v.trim();
    }

    private static final Map<PlacedFeature, String> NAMES = java.util.Collections.synchronizedMap(new IdentityHashMap<>());

    static String name(WorldGenLevel level, PlacedFeature f) {
        String n = NAMES.get(f);
        if (n != null) return n;
        n = level.registryAccess().lookupOrThrow(Registries.PLACED_FEATURE).getResourceKey(f)
                .map(k -> k.identifier().toString()).orElse("");
        NAMES.put(f, n);
        return n;
    }

    /**
     * Whether the biome filter passes the feature at {@code pos}: TRUE or FALSE when Ranges decides, null when vanilla's
     * own check does (a vanilla world's features always null).
     */
    /** How far a vanilla geode's shell can reach from its placed origin, with room to spare (its outer layer and offsets). */
    static final int GEODE_REACH = 16;

    public static Boolean shouldPlace(PlacementContext ctx, BlockPos pos) {
        if (!(ctx.generator() instanceof RangesChunkGenerator g) || g.world() == null || ctx.topFeature().isEmpty()) return null;
        World world = g.world();
        WorldGenLevel level = ctx.level();
        String name = name(level, ctx.topFeature().get());
        int x = pos.getX(), y = pos.getY(), z = pos.getZ();
        if (geothermalBlocksTree(name, world, x, z)) return false;
        if (!name.startsWith("ranges:")) {
            if (name.equals("minecraft:sulfur_pool")) return false;
            // (vanilla's geodes are placed after the rivers' ways are cut: one on a passage or a shaft would close it)
            if (name.equals("minecraft:amethyst_geode") && Deep.nearWays(world, x, y, z, GEODE_REACH)) return false;
            if (name.contains("spring_") || name.contains("lake_lava")) {
                Boolean ok = vanillaFluidAllowed(name, world, x, y, z, (sx, sz) -> level.hasChunk(sx >> 4, sz >> 4)
                        ? level.getHeight(Heightmap.Types.WORLD_SURFACE_WG, sx, sz) : Integer.MAX_VALUE);
                return ok == null || ok ? null : false;
            }
            return vanillaFeatureInWater(name, world, x, z) ? false : null;
        }
        switch (name) {
            case Decoration.DETAIL -> {
                set(level, Detail.plan(world, x & ~15, z & ~15, speciesLook(level)), 2);
                return false;
            }
            case Decoration.CAVES -> {
                // (vanilla's caves in the special regions restyled first: the tiers' own decoration goes over it)
                // (kept 2 blocks off each structure piece: a structure's start box, a mineshaft's, can span a region)
                List<Placed> restyle = new ArrayList<>();
                Restyle.decorate(world, x & ~15, z & ~15, restyleLook(level), deepDark(level), restyle);
                List<BoundingBox> pieces = pieces(level, x >> 4, z >> 4, 2);
                if (!pieces.isEmpty()) restyle.removeIf(p -> pieces.stream().anyMatch(b -> b.isInside(p.x(), p.y(), p.z())));
                List<Placed> plan = Caves.decorate(world, x & ~15, z & ~15, cavesLook(level));
                List<BoundingBox> boxes = starts(level, x >> 4, z >> 4);
                if (!boxes.isEmpty()) plan.removeIf(p -> boxes.stream().anyMatch(b -> b.isInside(p.x(), p.y(), p.z())));
                set(level, restyle, 2);
                set(level, plan, 2);
                return false;
            }
            case Decoration.GEOTHERMAL -> {
                int cx = (x & ~15) + 8, cz = (z & ~15) + 8;
                boolean sulfur = false;
                for (int by = -48; by <= 32; by += 16)
                    sulfur |= level.getBiome(new BlockPos(cx, by, cz)).unwrapKey()
                            .map(k -> k.identifier().toString().equals("minecraft:sulfur_caves")).orElse(false);
                set(level, geothermalPlan(world, x, z, sulfur, speciesLook(level)), 2);
                // (the chunk's last decoration: nothing left that can't stand where it is, mc/Supports)
                if (Supports.ON) Supports.sweepAround(level, x >> 4, z >> 4);
                return false;
            }
            default -> {}
        }
        Boolean allowed = featureAllowed(name, world, x, z);
        if (allowed == null) return null;
        if (!allowed) return false;
        if (Species.isSpecies(name)) {
            set(level, speciesPlan(name, world, x, y, z, speciesLook(level)), 19);
            return false;
        }
        if (name.startsWith("ranges:tree/") || name.startsWith("ranges:plant/") || name.startsWith("ranges:rock/")) return true;
        return null;
    }

    // ---- reading and writing the region ------------------------------------------------------------------------------

    private static String blockName(BlockState s) {
        return BuiltInRegistries.BLOCK.getKey(s.getBlock()).toString();
    }

    /**
     * Whether a block may be read by the decoration: in the build height and in vanilla's write radius round the chunk
     * being decorated (the 3 x 3 of chunks; 26.4's WorldGenRegion logs a read further off as unsafe, and its chunk may
     * still be changing). A block past it reads as OTHER, as one not loaded did before.
     */
    private static boolean readable(WorldGenLevel level, BlockPos p) {
        if (level.isOutsideBuildHeight(p.getY()) || !level.hasChunk(p.getX() >> 4, p.getZ() >> 4)) return false;
        return !(level instanceof WorldGenRegion r) || r.isWithinWriteZone(p);
    }

    private static Species.Look speciesLook(WorldGenLevel level) {
        IdentityHashMap<BlockState, Species.Cell> cells = new IdentityHashMap<>();
        BlockPos.MutableBlockPos p = new BlockPos.MutableBlockPos();
        return (x, y, z) -> {
            if (!readable(level, p.set(x, y, z))) return Species.Cell.OTHER;
            return cells.computeIfAbsent(level.getBlockState(p), s -> Species.cell(blockName(s)));
        };
    }

    private static Caves.Look cavesLook(WorldGenLevel level) {
        IdentityHashMap<BlockState, Caves.Cell> cells = new IdentityHashMap<>();
        BlockPos.MutableBlockPos p = new BlockPos.MutableBlockPos();
        return (x, y, z) -> {
            if (!readable(level, p.set(x, y, z))) return Caves.Cell.OTHER;
            return cells.computeIfAbsent(level.getBlockState(p), s -> Caves.cell(blockName(s)));
        };
    }

    private static Restyle.Look restyleLook(WorldGenLevel level) {
        IdentityHashMap<BlockState, Integer> kinds = new IdentityHashMap<>();
        BlockPos.MutableBlockPos p = new BlockPos.MutableBlockPos();
        return (x, y, z) -> {
            if (!readable(level, p.set(x, y, z))) return Restyle.OTHER;
            return kinds.computeIfAbsent(level.getBlockState(p), s -> Restyle.kind(blockName(s)));
        };
    }

    private static Restyle.Dark deepDark(WorldGenLevel level) {
        BlockPos.MutableBlockPos p = new BlockPos.MutableBlockPos();
        return (x, y, z) -> level.hasChunk(x >> 4, z >> 4) && level.getBiome(p.set(x, y, z)).is(Biomes.DEEP_DARK);
    }

    private static void set(WorldGenLevel level, List<Placed> plan, int flags) {
        if (plan == null) return;
        BlockPos.MutableBlockPos p = new BlockPos.MutableBlockPos();
        for (Placed b : plan) level.setBlock(p.set(b.x(), b.y(), b.z()), Fill.state(b.block()), flags);
    }

    /** The boxes of the pieces of the structures referencing the chunk, each grown by {@code m} blocks. */
    private static List<BoundingBox> pieces(WorldGenLevel level, int cx, int cz, int m) {
        List<BoundingBox> out = new ArrayList<>();
        ChunkAccess chunk = level.getChunk(cx, cz);
        chunk.getAllReferences().forEach((structure, refs) -> {
            for (long r : refs) {
                int sx = (int) r, sz = (int) (r >> 32);
                if (!level.hasChunk(sx, sz)) continue;
                StructureStart s = level.getChunk(sx, sz, ChunkStatus.STRUCTURE_STARTS).getStartForStructure(structure);
                if (s == null) continue;
                for (var piece : s.getPieces()) out.add(piece.getBoundingBox().inflatedBy(m));
            }
        });
        return out;
    }

    /** The boxes of the structure starts referencing the chunk (Horizon's {@code world.starts}). */
    private static List<BoundingBox> starts(WorldGenLevel level, int cx, int cz) {
        List<BoundingBox> out = new ArrayList<>();
        ChunkAccess chunk = level.getChunk(cx, cz);
        chunk.getAllReferences().forEach((structure, refs) -> {
            for (long r : refs) {
                int sx = (int) r, sz = (int) (r >> 32);
                if (!level.hasChunk(sx, sz)) continue;
                StructureStart s = level.getChunk(sx, sz, ChunkStatus.STRUCTURE_STARTS).getStartForStructure(structure);
                if (s != null && !s.getPieces().isEmpty()) out.add(s.getBoundingBox());
            }
        });
        return out;
    }

    // ---- terrain.rs ---------------------------------------------------------------------------------------------------

    /** Whether Ranges' placed feature may go at x z by its rule on the map; null where it has no rule. */
    static Boolean featureAllowed(String name, World world, int x, int z) {
        Ecology.Rule rule = Ecology.placement(name);
        if (rule == null) return null;
        // (a species' builder finds its own spot in the chunk, and keeps out of the water itself)
        if (!Species.isSpecies(name) && inWater(world, rule, name, x, z)) return false;
        return Ecology.allows(rule, world, x, z);
    }

    /** Whether a feature would stand in the map's water (a tree not even a block from it; a mangrove not within 3). */
    static boolean inWater(World world, Ecology.Rule rule, String name, int x, int z) {
        Ecology.Rule.Kind k = rule.kind();
        boolean tree = k == Ecology.Rule.Kind.TREE || k == Ecology.Rule.Kind.STOCK;
        int reach = 0;
        if (tree) reach = 1;
        else if (k == Ecology.Rule.Kind.PLANT) {
            boolean waterPlant = rule.index() < Plants.PLANTS.length
                    && Plants.PLANTS[rule.index()].community() == Plants.Community.WATER;
            if (waterPlant) return false;
        }
        boolean mangrove = name.contains("mangrove");
        if (tree && mangrove) reach = 3;
        if (name.contains("fallen")) reach = 6;
        for (int dz = -reach; dz <= reach; dz++)
            for (int dx = -reach; dx <= reach; dx++) {
                Column c = world.cachedColumn(x + dx, z + dz);
                boolean stream = c.water > Column.DRY && c.water > c.bottom;
                if (stream || (dx == 0 && dz == 0 && c.ground < 63.0f && (tree && !mangrove || !tree))) return true;
            }
        return false;
    }

    /** Where species were built (name, origin), for the probes. */
    public static final List<Object[]> BUILT = java.util.Collections.synchronizedList(new ArrayList<>());
    public static volatile boolean speciesOff;

    /** A tree species' blocks where its placed feature is kept in the chunk holding x z (terrain.rs species_plan). */
    static List<Placed> speciesPlan(String name, World world, int px, int py, int pz, Species.Look look) {
        if (!Species.isSpecies(name) || speciesOff) return null;
        int i = -1;
        for (int k = 0; k < Trees.FORMS.length; k++)
            if (Trees.FORMS[k].name().equals(name)) {
                i = k;
                break;
            }
        if (i < 0) return null;
        Trees.Landmark patch = Ecology.landmarkPatch(i);
        int per = patch == null ? 1 : patch.per(), spacing = patch == null ? 0 : patch.spacing();
        HashMap<Long, String> planned = new HashMap<>();
        HashMap<Long, int[]> where = new HashMap<>();
        List<int[]> origins = new ArrayList<>();
        for (Ecology.Spot spot : Ecology.landmarkSpots(world, i, px >> 4, pz >> 4)) {
            int x = spot.x(), z = spot.z();
            int sp = spacing;
            boolean close = false;
            for (int[] o : origins) close |= (o[0] - x) * (o[0] - x) + (o[2] - z) * (o[2] - z) < sp * sp;
            if (close) continue;
            if (Ecology.shoreGround(world, x, z) || Ecology.onCone(world, x, z) || world.cachedColumn(x, z).peak == 1) continue;
            Species.Look see = (ax, ay, az) -> {
                String b = planned.get(BlockPos.asLong(ax, ay, az));
                return b == null ? look.at(ax, ay, az) : Species.cell(b);
            };
            int g = (int) world.cachedColumn(x, z).ground;
            int y = g + 24;
            boolean found = false;
            for (int n = 0; n < 72; n++) {
                Species.Cell c = see.at(x, y - 1, z);
                if (c == Species.Cell.AIR || c == Species.Cell.PLANT || c == Species.Cell.LEAVES || c == Species.Cell.WATER) y--;
                else {
                    found = true;
                    break;
                }
            }
            if (!found) continue;
            List<Placed> plan = Species.plan(name, world.seed(), x, y, z, see);
            if (plan == null) continue;
            for (Placed p : plan) {
                long key = BlockPos.asLong(p.x(), p.y(), p.z());
                // (where two trees meet, wood over leaves)
                boolean wood = !p.block().contains("_leaves");
                String old = planned.get(key);
                if (wood || !(old != null && !old.contains("_leaves"))) {
                    planned.put(key, p.block());
                    where.put(key, new int[] {p.x(), p.y(), p.z()});
                }
            }
            BUILT.add(new Object[] {name, x, y, z});
            origins.add(new int[] {x, y, z});
            if (origins.size() >= Math.max(per, 1)) break;
        }
        if (planned.isEmpty()) return null;
        List<Placed> out = new ArrayList<>(planned.size());
        planned.forEach((k, b) -> {
            int[] p = where.get(k);
            out.add(new Placed(p[0], p[1], p[2], b));
        });
        // (logs before leaves before what hangs; then by place, so the order is the same every time)
        out.sort(Comparator.<Placed, Boolean>comparing(p -> !p.block().contains("_log") && !p.block().contains("_wood"))
                .thenComparing(p -> p.block().contains("hanging"))
                .thenComparingInt(Placed::y).thenComparingInt(Placed::x).thenComparingInt(Placed::z));
        return out;
    }

    private static final String[] WOODY_VANILLA = {"fallen_", "trees_", "tree", "bamboo"};
    private static final String[] PLANTS = {"flower", "patch_grass", "patch_tall_grass", "patch_large_fern", "patch_bush",
            "patch_berry", "patch_pumpkin", "patch_melon", "patch_dead_bush", "patch_leaf_litter", "patch_dry_grass",
            "patch_firefly", "mushroom_normal", "forest_rock"};

    private static boolean any(String[] list, String name) {
        for (String s : list) if (name.contains(s)) return true;
        return false;
    }

    /** Whether vanilla's own decoration would put a tree, a fallen log or a land plant in the map's water (and more). */
    static boolean vanillaFeatureInWater(String name, World world, int x, int z) {
        if (name.startsWith("minecraft:iceberg")) return true;
        // nothing of vanilla's in a volcano's crater but its ores
        if (name.startsWith("minecraft:") && !name.startsWith("minecraft:ore_") && world.cachedColumn(x, z).volcano.crater())
            return true;
        boolean woody = any(WOODY_VANILLA, name);
        if (!name.startsWith("minecraft:") || !(woody || any(PLANTS, name))) return false;
        if (woody && Ecology.shoreGround(world, x, z)) return true;
        if (Ecology.onCone(world, x, z) || (woody && world.cachedColumn(x, z).peak == 1)) return true;
        int reach = name.contains("fallen_") ? 6 : woody ? 1 : 0;
        for (int dz = -reach; dz <= reach; dz++)
            for (int dx = -reach; dx <= reach; dx++) {
                Column c = world.cachedColumn(x + dx, z + dz);
                if (c.water > Column.DRY && c.water > c.bottom) return true;
            }
        return false;
    }

    private static final java.util.Set<String> FLUIDS = java.util.Set.of("minecraft:spring_water", "minecraft:spring_lava",
            "minecraft:spring_lava_frozen", "minecraft:lake_lava_surface", "minecraft:lake_lava_underground");

    private static int sky(IntBinaryOperator surface, int x, int z, int r, int step) {
        int lo = Integer.MAX_VALUE;
        for (int dz = -r; dz <= r; dz += step)
            for (int dx = -r; dx <= r; dx += step) lo = Math.min(lo, surface.applyAsInt(x + dx, z + dz));
        return lo;
    }

    /** Whether vanilla's spring or lava feature may go at x y z (null: not one of them, or the rule is off). */
    static Boolean vanillaFluidAllowed(String name, World world, int x, int y, int z, IntBinaryOperator surface) {
        if (!FLUIDS.contains(name) || !FLUIDS_ON) return null;
        return switch (name) {
            case "minecraft:lake_lava_surface" -> false;
            case "minecraft:lake_lava_underground" -> y + 12 < sky(surface, x, z, 8, 4);
            case "minecraft:spring_lava", "minecraft:spring_lava_frozen" -> y + 6 < sky(surface, x, z, 2, 1);
            default -> {
                if (y + 1 < sky(surface, x, z, 1, 1)) yield true;
                Column c = world.cachedColumn(x, z);
                boolean near = c.toWater < SPRING_NEAR || c.toSea < SPRING_NEAR;
                float keep = near ? SPRING_BY_WATER : SPRING_DRY;
                float u = (float) (Ops.mix(world.seed() ^ 0x5B12_6A00L, (long) x, (long) y, (long) z) >>> 40) / (float) (1L << 24);
                yield u < keep;
            }
        };
    }

    private static final String[] WOODY = {"tree", "trees_", "bamboo", "vines", "cocoa", "mangrove", "fallen_", "huge_", "bush"};

    /** Whether a tree placed at x z is refused by the treeline about a geothermal patch. */
    static boolean geothermalBlocksTree(String name, World world, int x, int z) {
        if (!GEOTHERMAL_ON) return false;
        boolean woody = name.startsWith("ranges:tree/") || name.startsWith("ranges:stock/") || Species.isSpecies(name)
                || ((name.startsWith("minecraft:") || name.startsWith("ranges:plant/")) && any(WOODY, name));
        if (!woody) return false;
        return Detail.geoNear(world, x, z) && !Geothermal.treeKept(world, x, z);
    }

    /** The geothermal patches' blocks in the chunk holding x z (terrain.rs geothermal_plan). */
    static List<Placed> geothermalPlan(World world, int px, int pz, boolean sulfur, Species.Look look) {
        if (!GEOTHERMAL_ON) return null;
        int x0 = px & ~15, z0 = pz & ~15;
        List<Geothermal.Site> sites = Geothermal.sitesNear(world, x0 + 8, z0 + 8);
        if (sites.isEmpty()) return null;
        List<Placed> out = new ArrayList<>();
        for (int lz = 0; lz < 16; lz++)
            for (int lx = 0; lx < 16; lx++) {
                int x = x0 + lx, z = z0 + lz;
                Geothermal.Site s = null;
                for (Geothermal.Site t : sites)
                    if (Geothermal.reach(world.seed(), t, (double) x, (double) z) < 1.0) {
                        s = t;
                        break;
                    }
                if (s == null) continue;
                int g0 = (int) world.cachedColumn(x, z).ground;
                int y = g0 + 72;
                List<Integer> clear = new ArrayList<>();
                int found = Integer.MIN_VALUE;
                for (int n = 0; n < 130; n++) {
                    Species.Cell c = look.at(x, y, z);
                    if (c == Species.Cell.AIR) {
                    } else if (c == Species.Cell.PLANT || c == Species.Cell.LEAVES || c == Species.Cell.LOG) clear.add(y);
                    else if (c == Species.Cell.WATER) break;
                    else if (c == Species.Cell.OTHER && y > g0 + 4) clear.add(y);
                    else {
                        found = y;
                        break;
                    }
                    y--;
                }
                for (int cy : clear) out.add(new Placed(x, cy, z, "minecraft:air"));
                if (found == Integer.MIN_VALUE) continue;
                float toWater = world.cachedColumn(x, z).toWater;
                out.addAll(Geothermal.column(world.seed(), s, x, z, found, sulfur, toWater));
            }
        return out.isEmpty() ? null : out;
    }
}
