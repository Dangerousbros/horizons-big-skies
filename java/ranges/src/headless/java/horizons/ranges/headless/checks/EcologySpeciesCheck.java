package horizons.ranges.headless.checks;

import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
import horizons.ranges.map.Species;
import horizons.ranges.map.Species.Cell;
import java.util.ArrayList;
import java.util.List;

/**
 * The species (Species.plan) built in a made-up world, against Rust's species.rs: what each block name is to a tree,
 * and 40 plans of each species (their block count, an FNV hash over every block in order, and the first block).
 */
public final class EcologySpeciesCheck implements Check {
    @Override
    public String name() {
        return "ecology species";
    }

    /** The probe's fake world ({@code fake} in rust-probe/ecology/src/main.rs). */
    static Cell fake(int x, int y, int z) {
        long h = Ops.mix(0xEC0FL, x, z);
        long region = Ops.mix(0xEC10L, x >> 3, z >> 3);
        boolean wet = Long.remainderUnsigned(region >>> 8, 6) == 0;
        int g = wet ? 62 : 63 + (int) Long.remainderUnsigned(region, 3) + (Long.remainderUnsigned(h, 7) == 0 ? 1 : 0);
        if (y < g) return y >= g - 2 ? Cell.SOIL : Cell.STONE;
        if (y == g) {
            int k = (int) Long.remainderUnsigned(h >>> 8, 10);
            if (k <= 6) return Cell.SOIL;
            if (k == 7) return Cell.SAND;
            if (k == 8) return wet ? Cell.SOIL : Cell.STONE;
            return wet ? Cell.SAND : Cell.OTHER;
        }
        if (wet && y <= 64) return Cell.WATER;
        if (y == g + 1) {
            int k = (int) Long.remainderUnsigned(h >>> 16, 8);
            return k <= 1 ? Cell.PLANT : k == 2 ? Cell.LEAVES : Cell.AIR;
        }
        return Cell.AIR;
    }

    /** The block names the golden reads (the probe's CELL_NAMES). */
    static final String[] CELL_NAMES = {
        "minecraft:air", "cave_air", "void_air", "", "minecraft:water", "minecraft:bubble_column", "minecraft:grass_block",
        "minecraft:dirt", "minecraft:coarse_dirt", "minecraft:podzol", "minecraft:rooted_dirt", "minecraft:mud",
        "minecraft:moss_block", "minecraft:mycelium", "minecraft:farmland", "minecraft:muddy_mangrove_roots",
        "minecraft:pale_moss_block", "minecraft:dirt_path", "minecraft:clay", "minecraft:sand", "minecraft:red_sand",
        "minecraft:suspicious_sand", "minecraft:snow", "minecraft:vine", "minecraft:short_grass", "minecraft:tall_grass",
        "minecraft:fern", "minecraft:large_fern", "minecraft:dead_bush", "minecraft:bush", "minecraft:short_dry_grass",
        "minecraft:tall_dry_grass", "minecraft:leaf_litter", "minecraft:moss_carpet", "minecraft:pale_moss_carpet",
        "minecraft:pink_petals", "minecraft:wildflowers", "minecraft:sweet_berry_bush", "minecraft:firefly_bush",
        "minecraft:seagrass", "minecraft:tall_seagrass", "minecraft:lily_pad", "minecraft:glow_lichen",
        "minecraft:oak_leaves", "minecraft:oak_leaves[persistent=true]", "minecraft:jungle_leaves", "minecraft:oak_log",
        "minecraft:oak_log[axis=x]", "minecraft:acacia_wood", "minecraft:crimson_stem", "minecraft:mangrove_roots",
        "minecraft:poppy", "minecraft:dandelion", "minecraft:cornflower", "minecraft:red_tulip", "minecraft:oak_sapling",
        "minecraft:brown_mushroom", "minecraft:blue_orchid", "minecraft:allium", "minecraft:azure_bluet",
        "minecraft:oxeye_daisy", "minecraft:lily_of_the_valley", "minecraft:rose_bush", "minecraft:peony",
        "minecraft:lilac", "minecraft:sunflower", "minecraft:open_eyeblossom", "minecraft:cactus_flower",
        "minecraft:stone", "minecraft:cobblestone", "minecraft:mossy_cobblestone", "minecraft:gravel",
        "minecraft:terracotta", "minecraft:red_terracotta", "minecraft:snow_block", "minecraft:andesite",
        "minecraft:diorite", "minecraft:granite", "minecraft:tuff", "minecraft:calcite", "minecraft:sandstone",
        "minecraft:smooth_sandstone", "minecraft:deepslate", "minecraft:packed_ice", "minecraft:ice", "minecraft:blue_ice",
        "minecraft:lava", "minecraft:magma_block", "minecraft:bedrock", "minecraft:hanging_roots", "minecraft:mushroom_stem",
        "minecraft:red_mushroom_block", "minecraft:pale_hanging_moss", "minecraft:blackstone", "minecraft:basalt",
    };

    @Override
    public boolean run(List<String> out) throws Exception {
        List<String> got = new ArrayList<>();
        for (String n : CELL_NAMES) got.add("cell \"" + n + "\" " + Species.cell(n).ordinal());
        int built = 0, refused = 0;
        for (int k = 0; k < Species.NAMES.length; k++) {
            String name = Species.NAMES[k];
            got.add("species " + k + " " + name + " " + EcologyGolden.bit(Species.isSpecies(name)));
            for (int j = 0; j < 40; j++) {
                int ox = -200 + 37 * j + 3 * k, oy = 70, oz = 150 - 29 * j + 11 * k;
                List<Placed> plan = Species.plan(name, EcologyGolden.SEED + j, ox, oy, oz, EcologySpeciesCheck::fake);
                if (plan == null) {
                    got.add("plan " + k + " " + j + " none");
                    refused++;
                    continue;
                }
                built++;
                long h = EcologyGolden.FNV0;
                for (Placed p : plan) {
                    h = EcologyGolden.fnvInt(h, p.x());
                    h = EcologyGolden.fnvInt(h, p.y());
                    h = EcologyGolden.fnvInt(h, p.z());
                    h = EcologyGolden.fnv(h, p.block());
                }
                Placed f = plan.get(0);
                got.add("plan " + k + " " + j + " " + plan.size() + " " + EcologyGolden.hex64(h) + " " + f.x() + " " + f.y()
                        + " " + f.z() + " " + f.block());
            }
        }
        out.add("  ecology species: " + built + " plans built, " + refused + " refused");
        // (the Rust probe's Cell order is Air, Plant, Water, Leaves, Log, Soil, Sand, Stone, Other: Cell's own order)
        return EcologyGolden.compare(name(), "ecology-species.txt", EcologyGolden.read("ecology-species.txt"), got, out);
    }
}
