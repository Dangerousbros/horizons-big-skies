package horizons.ranges.headless.checks;

import static horizons.ranges.headless.checks.EcologyGolden.bit;
import static horizons.ranges.headless.checks.EcologyGolden.f32;

import horizons.ranges.map.Ecology;
import horizons.ranges.map.Ecology.Rule;
import horizons.ranges.map.Plants;
import horizons.ranges.map.Trees;
import horizons.ranges.map.World;
import java.util.ArrayList;
import java.util.List;

/**
 * The placed features' rules against Rust (tests/ecology.rs {@code streamside_is_beside_a_stream},
 * {@code steep_sees_the_final_ground}, and every rule's answer): each feature name's rule; at a grid of columns every
 * rule's answer, the shore's bare ground, the volcano cone, the plant site and the plants' chances; every streamside
 * point on a 7-block grid; and the species' patches (their chunks, spots and whether they stand).
 */
public final class EcologyAllowsCheck implements Check {
    @Override
    public String name() {
        return "ecology allows";
    }

    static String rule(Rule r) {
        if (r == null) return "none";
        return switch (r.kind()) {
            case TREE -> "tree " + r.index();
            case STOCK -> "stock";
            case PLANT -> "plant " + r.index();
            case ROCK -> "rock " + r.index();
            case STREAMSIDE -> "streamside";
            case STEEP -> "steep";
        };
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        World world = EcologyGolden.world();
        List<String> got = new ArrayList<>();
        List<String> names = new ArrayList<>();
        for (Trees.Form f : Trees.FORMS) names.add(f.name());
        for (Plants.Plant p : Plants.PLANTS) names.add(p.name());
        names.addAll(List.of(Ecology.ROCKS));
        for (String n : Trees.STOCK) names.add(n.replace("minecraft:", "ranges:stock/"));
        names.addAll(List.of("ranges:tree/oak/none", "ranges:plant/none", "ranges:rock/none", "minecraft:oak",
                "ranges:mossy_clearing"));
        for (String n : names) got.add("placement " + n + " " + rule(Ecology.placement(n)));
        boolean ok = true;
        for (int z = -6000; z <= 6000; z += 379)
            for (int x = -6000; x <= 6000; x += 379) {
                StringBuilder tree = new StringBuilder(), plant = new StringBuilder(), rock = new StringBuilder();
                for (int i = 0; i < Trees.FORMS.length; i++) tree.append(Ecology.allows(Rule.tree(i), world, x, z) ? '1' : '0');
                for (int i = 0; i < Plants.PLANTS.length; i++)
                    plant.append(Ecology.allows(Rule.plant(i), world, x, z) ? '1' : '0');
                for (int i = 0; i < Ecology.ROCKS.length; i++) rock.append(Ecology.allows(Rule.rock(i), world, x, z) ? '1' : '0');
                StringBuilder chances = new StringBuilder();
                for (int i = 0; i < Plants.PLANTS.length; i++) {
                    float p = Ecology.plantChance(world, i, x, z);
                    if (p != 0.0f) {
                        if (chances.length() > 0) chances.append(',');
                        chances.append(i).append(':').append(f32(p));
                    }
                    if (!(p >= 0.0f && p <= 1.0f)) ok = false;
                }
                Ecology.PlantSite site = Ecology.plantSite(world, x, z);
                boolean steep = Ecology.allows(Rule.STEEP_RULE, world, x, z);
                // (steep_sees_the_final_ground: the rule is the final ground's slope)
                if (steep != (Ecology.groundSlope(world, x, z) >= Ecology.STEEP)) ok = false;
                got.add(x + " " + z + " " + bit(Ecology.allows(Rule.STOCK_RULE, world, x, z)) + " "
                        + bit(Ecology.allows(Rule.STREAMSIDE_RULE, world, x, z)) + " " + bit(steep) + " "
                        + bit(Ecology.shoreGround(world, x, z)) + " " + bit(Ecology.onCone(world, x, z)) + " "
                        + f32(Ecology.groundSlope(world, x, z)) + " " + tree + " " + plant + " " + rock + " " + site.biome + " "
                        + f32(site.grove) + " " + f32(site.edge) + " " + f32(site.wet) + " " + f32(site.sun) + " "
                        + bit(site.steep) + " " + bit(site.stony) + " " + bit(site.arid) + " " + bit(site.river) + " "
                        + f32(site.lush) + " " + chances);
            }
        int held = 0;
        for (int z = -1500; z < 1500; z += 7)
            for (int x = -1500; x < 1500; x += 7)
                if (Ecology.allows(Rule.STREAMSIDE_RULE, world, x, z)) {
                    got.add("streamside " + x + " " + z);
                    held++;
                    // (streamside_is_beside_a_stream: dry, within STREAMSIDE of the water)
                    var c = world.cachedColumn(x, z);
                    if (!(c.water <= horizons.ranges.map.Column.DRY && c.toWater > 0 && c.toWater <= Ecology.STREAMSIDE)) ok = false;
                }
        out.add("  ecology allows: " + held + " streamside points; invariants " + (ok ? "hold" : "BROKEN"));
        // (the plant site's sun is f32 sin: see EcologyGolden.compare)
        ok &= EcologyGolden.compare(name(), "ecology-allows.txt", EcologyGolden.read("ecology-allows.txt"), got, out, 4);
        ok &= landmarks(world, out);
        return ok;
    }

    private boolean landmarks(World world, List<String> out) throws Exception {
        List<String> got = new ArrayList<>();
        for (int i = 0; i < Trees.FORMS.length; i++) {
            if (Trees.FORMS[i].kind() != Trees.Kind.LANDMARK) continue;
            int[] hc = Ecology.landmark(i);
            Trees.Landmark p = Ecology.landmarkPatch(i);
            got.add("landmark " + i + " " + hc[0] + " " + hc[1] + " " + p.radius() + " " + f32(p.fill()) + " " + p.per() + " "
                    + p.spacing());
            for (int j = 0; j < 5; j++) {
                int x = -3000 + 1237 * j, z = 2500 - 1111 * j;
                int[] m = Ecology.landmarkChunk(world.seed(), i, hc[1], x, z);
                int mx = m[0], mz = m[1];
                got.add("chunk " + i + " " + x + " " + z + " " + mx + " " + mz);
                int[][] chunks = {{mx, mz}, {mx + 1, mz}, {mx, mz - 1}, {mx + 5 + j, mz - 3}};
                for (int[] k : chunks) {
                    StringBuilder spots = new StringBuilder();
                    for (Ecology.Spot s : Ecology.landmarkSpots(world, i, k[0], k[1])) {
                        if (spots.length() > 0) spots.append(',');
                        spots.append(s.x()).append(':').append(s.z()).append(':').append(f32(s.chance()));
                    }
                    boolean allowed = Ecology.allows(Rule.tree(i), world, k[0] * 16 + 5, k[1] * 16 + 9);
                    got.add("spots " + i + " " + k[0] + " " + k[1] + " " + bit(allowed) + " " + spots);
                }
            }
        }
        return EcologyGolden.compare(name(), "ecology-landmarks.txt", EcologyGolden.read("ecology-landmarks.txt"), got, out);
    }
}
