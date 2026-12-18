package horizons.ranges.headless.checks;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import horizons.ranges.map.Sites;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.List;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.levelgen.LegacyRandomSource;
import net.minecraft.world.level.levelgen.WorldgenRandom;
import net.minecraft.world.level.levelgen.structure.placement.RandomSpreadType;

/**
 * Structure sites against Minecraft 26.4 itself: each set Sites knows (Sites.SETS, from the Rust) is in the game's
 * data with the same salt, spacing and separation, a linear random spread, and the kind its name maps to; and
 * Sites.potentialChunk (the Rust's port of the placement, used by the measures) picks the same chunk as the game's
 * RandomSpreadStructurePlacement.getPotentialStructureChunk (which the game hook, StructureSites, uses), done here on
 * the game's own random.
 */
public final class SitesVanillaCheck implements Check {
    private static final String[] NAMES = {"villages", "pillager_outposts", "desert_pyramids", "igloos", "jungle_temples",
            "swamp_huts", "abandoned_camp"};

    @Override
    public String name() {
        return "sites-vanilla";
    }

    /**
     * RandomSpreadStructurePlacement.getPotentialStructureChunk as the 26.4 class has it (javap), on the game's own
     * random (WorldgenRandom over LegacyRandomSource, RandomSpreadType.LINEAR): the class itself can't be made without
     * the game's bootstrap, which takes seconds and takes over stdout. Any chunk of a cell names the cell.
     */
    static ChunkPos potentialStructureChunk(long seed, Sites.SpreadSet set, int cx, int cz) {
        int spacing = set.spacing();
        int gx = Math.floorDiv(cx, spacing), gz = Math.floorDiv(cz, spacing);
        WorldgenRandom random = new WorldgenRandom(new LegacyRandomSource(0L));
        random.setLargeFeatureWithSalt(seed, gx, gz, set.salt());
        int limit = spacing - set.separation();
        int x = RandomSpreadType.LINEAR.evaluate(random, limit);
        int z = RandomSpreadType.LINEAR.evaluate(random, limit);
        return new ChunkPos(gx * spacing + x, gz * spacing + z);
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        boolean ok = true;
        long[] seeds = {20261112L, 7932L, -4172144997902289642L};
        int compared = 0;
        for (int i = 0; i < Sites.SETS.length; i++) {
            Sites.SpreadSet set = Sites.SETS[i];
            String name = "minecraft:" + NAMES[i];
            JsonObject placement;
            try (InputStream in = SitesVanillaCheck.class.getResourceAsStream("/data/minecraft/worldgen/structure_set/" + NAMES[i] + ".json")) {
                if (in == null) {
                    out.add("  sites-vanilla: " + name + " not in the game's data");
                    ok = false;
                    continue;
                }
                placement = JsonParser.parseReader(new InputStreamReader(in, StandardCharsets.UTF_8)).getAsJsonObject()
                        .getAsJsonObject("placement");
            }
            boolean same = Sites.Kind.ofSet(name) == set.kind()
                    && placement.get("type").getAsString().equals("minecraft:random_spread")
                    && (!placement.has("spread_type") || placement.get("spread_type").getAsString().equals("linear"))
                    && placement.get("salt").getAsInt() == set.salt()
                    && placement.get("spacing").getAsInt() == set.spacing()
                    && placement.get("separation").getAsInt() == set.separation();
            if (!same) {
                out.add("  sites-vanilla: " + name + " differs: game " + placement + ", Sites " + set);
                ok = false;
            }
            for (long seed : seeds) {
                for (int gz = -12; gz < 12; gz++) {
                    for (int gx = -12; gx < 12; gx++) {
                        int[] p = Sites.potentialChunk(seed, set.salt(), set.spacing(), set.separation(), gx, gz);
                        ChunkPos g = potentialStructureChunk(seed, set, gx * set.spacing() + (gx & 7), gz * set.spacing() + 3);
                        compared++;
                        if (g.x() != p[0] || g.z() != p[1]) {
                            if (ok) out.add("  sites-vanilla: " + name + " seed " + seed + " cell " + gx + " " + gz + ": game "
                                    + g.x() + " " + g.z() + ", Sites " + p[0] + " " + p[1]);
                            ok = false;
                        }
                    }
                }
            }
        }
        out.add("  sites-vanilla: " + Sites.SETS.length + " sets against the game's data, " + compared
                + " cells against its placement");
        return ok;
    }
}
